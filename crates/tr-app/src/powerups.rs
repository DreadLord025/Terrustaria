//! W4-a6 — the permanent power-up consumables: `Player.ItemCheck`'s
//! `ItemCheck_UseLifeCrystal` / `UseLifeFruit` / `UseManaCrystal` /
//! `UseDemonHeart` / `UseMinecartPowerUp` / `UseArtisanLoaf` /
//! `UseCombatBook` / `UseTorchGodsFavor` / `UsePeddlersSatchel` /
//! `UsePetLicenses` / `UseShimmerPermanentItems`
//! (`Player.cs:45664-45895`) — the full power-up cluster — plus the
//! `ItemCheck_TryDestroyingDrones` remote arms (`:45717-45744`, the
//! 5451/5738 weapons' mid-swing kill).
//!
//! Every arm rides the C# mid-swing gate `itemAnimation > 0 &&
//! ItemTimeIsZero` (`:4051`): the use START (`ApplyItemAnimation`) ran on
//! the press tick, the grant fires on the first action tick inside the
//! animation and `ApplyItemTime` (`:4404-4407`) re-arms the cadence. The
//! machine is the boss-spawner / recall shape (`editing.rs`'s summon gate,
//! `recall_teleport::recall_item_check`): a press edge starts the swing,
//! the grant lands when `item_time` reads zero inside the running swing.
//! A REFUSED arm (cap reached) keeps re-checking each action tick — the
//! C# gate never consumes on a refusal — and the generic consumable tail
//! (`:43691-43737`) only pays the stack when `ApplyItemTime` ran
//! (`itemTimeMax != 0 && itemTime == itemTimeMax`), so a refused use does
//! NOT consume.
//!
//! The stack decrement runs on the grant tick (`:43728-43731`); the
//! 0-stack slot keeps its type through the swing and `TurnToAir`s at the
//! `itemAnimation == 0` head (`:43234-43238`, the `buckets.rs:89-99` fold).
//! The `NetMessage.SendData` rows are no longer folded out: `4 PlayerInfo`
//! rides `App::send_player_identity_push`, `61` selectors ride
//! `C2s::SpawnBossEvent` from clients, and the host broadcasts the world
//! line + `7 WorldInfo` (`use_combat_book` shape; C0350-C0354).
//!
//! Achievement targeting (W4-a6 reconcile fix): the C#'s
//! `HandleSpecialEvent` completes ONE row's condition
//! (`GetCondition("STAR_POWER", "Use").Complete()`,
//! `AchievementsHelper.cs:288-379`); the port now carries the row-targeted
//! `AchievementManager::complete_condition` (the g88 `complete_named` /
//! c36 `complete_condition` shape, research/138 §3 keep-one) — the earlier
//! `notify_custom("Use")` broadcast completed every `Flag("Use")` row at
//! once and was LESS faithful than both claimants; replaced here.

use crate::app::App;
use crate::item::ItemSlot;
use crate::registry;
use crate::world_sim::editing::start_swing_extras;
use crate::app::netmodules::ModuleBody as _;

/// One 60 Hz tick in seconds (the `editing.rs` constant).
const ONE_TICK_SECS: f32 = 1.0 / 60.0;

/// The integer tick count off a seconds timer (`editing.rs::ticks_of`).
fn ticks_of(secs: f32) -> i32 {
    (secs * 60.0).round() as i32
}

/// The held item's prefixed `useTime` in seconds — `Player.ApplyItemTime`
/// → `SetItemTime(sItem.useTime)` (`Player.cs:4404-4407`, the INSTANCE
/// value; `recall_teleport::use_time_secs` convention).
fn use_time_secs(held: ItemSlot) -> f32 {
    crate::prefix::prefixed_stats(held.kind, held.prefix)
        .map(|s| s.use_time as f32 * ONE_TICK_SECS)
        .filter(|t| *t > 0.0)
        .unwrap_or_else(|| {
            registry::get(held.kind)
                .map(|d| d.use_time as f32 * ONE_TICK_SECS)
                .filter(|t| *t > 0.0)
                .unwrap_or_else(|| crate::item::use_animation_secs_of(held.kind, held.prefix))
        })
}

/// The power-up kinds this machine owns — the `ItemCheck_Use*` cluster's
/// ids (`Player.cs:44008-44014`'s call row). 3335 / 5289 / 5043 are NOT here:
/// `permanent_upgrades` and `torch_god_favor_use` own those three arms and
/// run earlier in `editing.rs` (a08-pw01-1).
pub(crate) fn is_powerup(kind: u16) -> bool {
    // 29 / 109 / 1291 are owned by `crystals.rs` (Life/Mana Crystal) and
    // `life_fruit.rs` (Life Fruit), which `editing.rs` calls at their own
    // C# `:44008-44010` slots (c5108/c5109/c5110/c5111 keep-one).
    matches!(
        kind,
        5326 | 4382 | 5336 | 5343 | 4829 | 4830 | 4910 | 5337..=5342
    )
}

/// The mid-swing grant dispatch — the C# call order
/// (`Player.cs:44008-44014`): LifeCrystal → LifeFruit → ManaCrystal →
/// DemonHeart → MinecartPowerUp → TorchGodsFavor → ArtisanLoaf. Returns
/// true when the grant fired (the stack pays one).
///
/// NOTE (a08-pw01-1): `editing.rs:2946-2962` owns 3335 / 5289 / 5043
/// (`permanent_upgrades::demon_heart_item_check` /
/// `minecart_powerup_item_check` / `torch_god_favor_use::
/// torch_gods_favor_item_check`) and runs BEFORE `powerup_item_check`
/// (`:2971`); those kinds are therefore not in [`is_powerup`] and have no arm
/// here. Both owners now carry the C# head gate
/// `!JustDroppedAnItem && IsAllowedToHoldItems` (`Player.cs:43257`, matching
/// `:679` here), so a drop-tick press refuses in every lane.
fn run_powerup_arm(app: &mut App, held: ItemSlot) -> bool {
    run_powerup_arm_with(app, held, |app, npc_type| {
        crate::town_arrival_pets::exchange_resident_pet(
            &mut app.npcs,
            npc_type,
            app.rngs.stream(crate::app::RngKey::UpdatePlayers),
            Some((&mut app.gore, &app.world)),
        )
    })
}

/// [`run_powerup_arm`] with the pet-license exchange leg factored out so a
/// witness can pin the Fail arm (`NPC.cs:81893-81896`): a seeded `Main.rand`
/// stream cannot repeat the old variation 100 times (`NPC.cs:81920-81927`).
fn run_powerup_arm_with(
    app: &mut App,
    held: ItemSlot,
    exchange: impl FnOnce(&mut App, i32) -> bool,
) -> bool {
    if ticks_of(app.swing) <= 0 || ticks_of(app.item_time) != 0 {
        return false;
    }
    let fired = match held.kind {
        5326 => use_artisan_loaf(app),
        4382 | 5336 => use_combat_book(app, held.kind),
        5343 => use_peddlers_satchel(app),
        4829 | 4830 | 4910 => use_pet_license_with(app, held.kind, exchange),
        5337..=5342 => use_shimmer_permanent(app, held.kind),
        _ => false,
    };
    if fired {
        // `ApplyItemTime(sItem)` (`:45782`/`:45750`) — the ACTION cadence
        // re-arms; the swing keeps running. Read off the pre-consume slot.
        app.item_time = use_time_secs(held);
        app.item_time_max = app.item_time;
        consume_one(app);
    }
    fired
}

/// The generic consumable tail (`Player.cs:43691-43737`): one per granted
/// use — `CanConsumeConsumableItem` is `return true` (`:5491-5494`), the
/// crystals are neither ranged nor coins nor ForceConsumption. On the last
/// unit the stack hits 0 and `itemTime = itemAnimation` (`:43732-43735`);
/// the 0-stack slot is `TurnToAir`'d at the `itemAnimation == 0` head
/// (`:43234-43238`) by `powerup_item_check`.
fn consume_one(app: &mut App) {
    let empty = {
        let slot = &mut app.inventory[app.selected];
        if slot.count > 0 {
            slot.count -= 1; // `:43728-43731`
        }
        slot.count == 0
    };
    if empty {
        // `:43732-43735`: `if (item.stack <= 0) itemTime = itemAnimation;`
        app.item_time = app.swing;
    }
}

/// `Player.ItemCheck_UseLifeCrystal` (`Player.cs:45778-45792`): superseded by
/// `crystals.rs::try_use_life_crystal` (single owner, c5108/c5110).
/// `Player.ItemCheck_UseLifeFruit` (`Player.cs:45762-45776`): superseded by
/// `life_fruit.rs::try_use_life_fruit`; the marker is kept for the anchor
/// canary (`anchors.txt`) until the row is retired.
#[allow(dead_code)]
fn use_life_fruit(app: &mut App) -> bool {
    let (life_after, mana_base) = {
        let Some(p) = app.player.as_mut() else {
            return false;
        };
        if !(400..500).contains(&p.life_max_base) {
            return false;
        }
        p.life_max_base += 5;
        p.max_hp += 5;
        p.stat_life_max2 += 5; // `:45768` the effective statLifeMax2
        p.hp += 5;
        // `HealEffect(5)` (`:45772`) — the RAW 5 text, no statLife cap.
        (p.life_max_base, p.mana_max_base)
    };
    crate::potions::spawn_heal_text(app, 5);
    let _ = app.achievements.complete_condition("GET_A_LIFE", "Use"); // `:45774` case 2
    if life_after == 500 && mana_base == 200 {
        let _ = app.achievements.complete_condition("TOPPED_OFF", "Use");
    }
    true
}

/// `Player.ItemCheck_UseArtisanLoaf` (`Player.cs:45688-45696`):
/// `!ateArtisanBread` → `ateArtisanBread = true` — the permanent +4-tile
/// crafting reach (`AdjTiles`, `:36008`, the `craft.rs` consumer). The
/// `SendData(4)` sync (`:45694`) rides `App::send_player_identity_push`
/// (client sends its `4 PlayerInfo`, host broadcasts it, SP is a no-op).
fn use_artisan_loaf(app: &mut App) -> bool {
    {
        let Some(p) = app.player.as_mut() else {
            return false;
        };
        if p.ate_artisan_bread {
            return false;
        }
        p.ate_artisan_bread = true;
    }
    app.send_player_identity_push(); // `:45694`
    true
}

/// `Player.ItemCheck_UseCombatBook` (`Player.cs:45794-45822`): the 4382
/// arm gates `!NPC.combatBookWasUsed`, the 5336 arm
/// `!NPC.combatBookVolumeTwoWasUsed` — each grants `ApplyItemTime`; the
/// netMode==0 arm raises the flag and prints the `Misc.*Used` line in the
/// World colour (`Main.NewText`, `:45802`/`:45815`), the netMode!=0 arm
/// sends `61` with the -11/-17 selector (A05-0038: a client sends
/// `C2s::SpawnBossEvent`; a host applies the flag, broadcasts the line and
/// re-pushes `7 WorldInfo`). The statics are World fields (the S1-P-i35
/// standing-in). The town stat ladder (`NPC.cs:53631-53644`) reads both
/// flags through `TownEnv.combat_book`/`combat_book_two`.
fn use_combat_book(app: &mut App, kind: u16) -> bool {
    let vol_two = kind != 4382;
    let already = if vol_two {
        app.world.combat_book_volume_two_was_used
    } else {
        app.world.combat_book_was_used
    };
    if already {
        return false;
    }
    let key = if vol_two {
        "Misc.CombatBookVolumeTwoUsed"
    } else {
        "Misc.CombatBookUsed"
    };
    if matches!(app.net, crate::app::NetRole::Client(_)) {
        if let crate::app::NetRole::Client(client) = &app.net {
            client.send(&crate::net::C2s::SpawnBossEvent(crate::net::SpawnBossEvent {
                player: app.local_id as i16,
                event: if vol_two { -17 } else { -11 },
            }));
        }
        return true;
    }
    if vol_two {
        app.world.combat_book_volume_two_was_used = true; // `:45814`
    } else {
        app.world.combat_book_was_used = true; // `:45801`
    }
    let text = crate::lang::text(key);
    let host = match &app.net {
        crate::app::NetRole::Host(server) => Some(server),
        _ => None,
    };
    crate::chat::broadcast_world_text(&mut app.chat, host, false, &text, crate::chat::COLOR_WORLD);
    app.net_world_repush();
    true
}

/// `Player.ItemCheck_UsePeddlersSatchel` (`Player.cs:45840-45855`):
/// `!NPC.peddlersSatchelWasUsed` → the flag + the `Misc.PeddlersSatchelUsed`
/// World-colour line on the SP/host arm; a client sends `61` with the -18
/// selector (C0351/C0352, the `use_combat_book` shape). The travel shop's
/// permanent extra stock slot reads the flag (`Chest.cs:1299-1302`,
/// `shop.rs::setup_travel_shop`).
fn use_peddlers_satchel(app: &mut App) -> bool {
    if app.world.peddlers_satchel_was_used {
        return false;
    }
    if matches!(app.net, crate::app::NetRole::Client(_)) {
        if let crate::app::NetRole::Client(client) = &app.net {
            client.send(&crate::net::C2s::SpawnBossEvent(crate::net::SpawnBossEvent {
                player: app.local_id as i16,
                event: -18,
            }));
        }
        return true;
    }
    app.world.peddlers_satchel_was_used = true; // `:45847`
    let text = crate::lang::text("Misc.PeddlersSatchelUsed");
    let host = match &app.net {
        crate::app::NetRole::Host(server) => Some(server),
        _ => None,
    };
    crate::chat::broadcast_world_text(
        &mut app.chat,
        host,
        false,
        &text,
        crate::chat::COLOR_WORLD,
    );
    app.net_world_repush(); // `:45852` `TrySendData(7)` on the host handler
    true
}

/// `Player.ItemCheck_UsePetLicenses` → `LicenseOrExchangePet` →
/// `NPC.UnlockOrExchangePet` (`Player.cs:45824-45838`, `:45910-45917`,
/// `NPC.cs:81873-81897`): the mid-swing gate is `ItemTimeIsZero &&
/// (!petBoughtFlag || NPC.AnyNPCs(npcType))` — a bought license only
/// re-fires while its pet is resident (the EXCHANGE path). On a client
/// (`netMode == 1`) the arm only sends `61` with the license selector
/// (-12/-13/-14) and leaves the world flags/NPCs alone (`:81876-81881`);
/// the SP/host purchase arm (`:81883-81888`) raises the bought flag,
/// broadcasts the `Misc.License*Used` World line and re-pushes `7
/// WorldInfo` (`TrySendData(7)`), and the exchange arm (`:81889-81896`)
/// rerolls + announces Success/Fail and pushes the rerolled `56` (C0353/C0354).
///
/// W4-f43b (research/138 §12.2's contract, leg 3 — the a6 else-arm
/// one-line dispatch): the g10 kinds carry 637/638/656 now, so the LIVE
/// `AnyNPCs` scan answers and the exchange leg is REACHABLE. The else-arm
/// dispatches to f43's wired `exchange_resident_pet`
/// (`town_arrival_pets.rs`, the live-Npc `RerollVariationForNPCType`
/// adapter — first resident, the ≤100-draw `Main.rand.Next(6)` reroll on
/// `RngKey::UpdatePlayers` (§10.2's use-context precedent), the
/// no-profile false, the legacy-0 roll, the heal + the genRand re-name)
/// and broadcasts `Misc.PetExchangeSuccess` on true / `Misc.PetExchangeFail`
/// on false (`NPC.cs:81889-81896`) — the C# ALWAYS chats on the exchange
/// and consumes either way (`:45914`); no flag re-raise, no license
/// re-print. The bought flags are World fields (the
/// `combat_book_was_used` standing-in); the town arrival gates
/// (`Main.cs:67741-67752`) are LIVE on this branch (f43's splice). The
/// exchange result is an argument (`run_powerup_arm` passes the real
/// `exchange_resident_pet`) so the Fail-chat/consume witness can inject
/// `false`.
fn use_pet_license_with(
    app: &mut App,
    kind: u16,
    exchange: impl FnOnce(&mut App, i32) -> bool,
) -> bool {
    let (npc_type, key, net_event) = match kind {
        4829 => (637, "Misc.LicenseCatUsed", -12),
        4830 => (638, "Misc.LicenseDogUsed", -13),
        4910 => (656, "Misc.LicenseBunnyUsed", -14),
        _ => return false,
    };
    let bought = match kind {
        4829 => app.world.bought_cat,
        4830 => app.world.bought_dog,
        _ => app.world.bought_bunny,
    };
    // `NPC.AnyNPCs(npcType)` (`NPC.cs:91133-91143`): active && type match.
    // The g10 kinds carry the net ids — a resident TownCat/Dog/Bunny
    // answers (W4-f43b).
    let any = app
        .npcs
        .iter()
        .any(|n| n.hp > 0 && n.kind.net_id() == npc_type);
    if bought && !any {
        return false; // `:45912` — no resident pet, no exchange
    }
    // `NPC.cs:81876-81881` — a client only requests the unlock/exchange via
    // `61` (`netMessageData` -12/-13/-14); the host applies it.
    if matches!(app.net, crate::app::NetRole::Client(_)) {
        if let crate::app::NetRole::Client(client) = &app.net {
            client.send(&crate::net::C2s::SpawnBossEvent(crate::net::SpawnBossEvent {
                player: app.local_id as i16,
                event: net_event,
            }));
        }
        return true;
    }
    let mut line_key = key;
    if !bought {
        match kind {
            4829 => app.world.bought_cat = true,
            4830 => app.world.bought_dog = true,
            _ => app.world.bought_bunny = true,
        }
    } else {
        // `RerollVariationForNPCType` (`:81889`) finds the resident pet
        // and rerolls it (`:81889-81896` — f43's wired
        // `exchange_resident_pet`, the roll on the use-context
        // `Main.rand` = `RngKey::UpdatePlayers`). Success/Fail both
        // consume one (`:45914`); no flag re-raise, no license re-print.
        // The burst rides the SAME use-context stream after the re-name
        // (`NPC.cs:81930-81938` SP arm; g10's kept gore half, batch-L).
        let resident = app
            .npcs
            .iter()
            .position(|n| n.hp > 0 && n.kind.net_id() == npc_type);
        let success = exchange(app, npc_type);
        if success {
            // `NPC.cs:81930-81939` — on the host a rerolled resident pushes
            // `56 UniqueTownNpcInfo` and broadcasts the PetExchange burst
            // (the `host_unlock_or_exchange_pet` shape in netglue.rs).
            if let crate::app::NetRole::Host(server) = &app.net {
                if let Some(idx) = resident {
                    if let Some(npc) = app.npcs.get(idx) {
                        server.broadcast(&crate::net::S2c::UniqueTownNpcInfo(
                            crate::net::UniqueTownNpcInfo {
                                npc: idx as i16,
                                info: Some((npc.given_name.clone(), npc.variation_index)),
                            },
                        ));
                        let (cx, cy) = npc.center();
                        let body = crate::app::netmodules::Particles {
                            kind: crate::orchestrator_dust::orchestra_kind::PET_EXCHANGE,
                            x: cx,
                            y: cy,
                            vx: npc.vx,
                            vy: npc.vy,
                            info: 0,
                            invoker: app.local_id as u8,
                        }
                        .encode();
                        server.broadcast(&crate::net::S2c::NetModule {
                            module: crate::app::netmodules::module_id::PARTICLES,
                            body,
                        });
                    }
                }
            }
        }
        line_key = if success {
            "Misc.PetExchangeSuccess" // `NPC.cs:81889-81891`
        } else {
            "Misc.PetExchangeFail" // `:81893-81896`
        };
    }
    let text = crate::lang::text(line_key);
    let host = match &app.net {
        crate::app::NetRole::Host(server) => Some(server),
        _ => None,
    };
    crate::chat::broadcast_world_text(
        &mut app.chat,
        host,
        false,
        &text,
        crate::chat::COLOR_WORLD,
    );
    if !bought {
        app.net_world_repush(); // `NPC.cs:81887` `TrySendData(7)`
    }
    true
}

/// `Player.ItemCheck_UseShimmerPermanentItems` (`Player.cs:45857-45895`):
/// six one-shot permanents, each gated on its own `used*` flag —
/// 5337 Aegis Crystal (`usedAegisCrystal`, the +0.2 lifeRegenTime,
/// `:19214-19217`), 5338 Aegis Fruit (`usedAegisFruit`, +4 defense,
/// `:12936-12939`), 5339 Arcane Crystal (`usedArcaneCrystal`, the mana
/// regen rows, `:19538-19541`/`:19561-19564`), 5340 Galaxy Pearl
/// (`usedGalaxyPearl`, +0.03 luck, `luck.rs`'s `RecalculateLuck` row),
/// 5341 Gummy Worm (`usedGummyWorm`, +3 fishing, `:12940-12943`),
/// 5342 Ambrosia (`usedAmbrosia`, the +0.05 speed triple, `:12944-
/// 12949`). The `SendData(4)` syncs ride `App::send_player_identity_push`
/// (A05-0038).
fn use_shimmer_permanent(app: &mut App, kind: u16) -> bool {
    let Some(p) = app.player.as_mut() else {
        return false;
    };
    match kind {
        5337 => {
            if p.used_aegis_crystal {
                return false;
            }
            p.used_aegis_crystal = true; // `:45862`
        }
        5338 => {
            if p.used_aegis_fruit {
                return false;
            }
            p.used_aegis_fruit = true; // `:45868`
        }
        5339 => {
            if p.used_arcane_crystal {
                return false;
            }
            p.used_arcane_crystal = true; // `:45874`
        }
        5340 => {
            if p.used_galaxy_pearl {
                return false;
            }
            p.used_galaxy_pearl = true; // `:45880` — the Player field is the
            // persistence owner; `update_luck` mirrors it into LuckState
            // (the g90 lane-7 shape, research/138 §2).
        }
        5341 => {
            if p.used_gummy_worm {
                return false;
            }
            p.used_gummy_worm = true; // `:45886`
        }
        5342 => {
            if p.used_ambrosia {
                return false;
            }
            p.used_ambrosia = true; // `:45892`
        }
        _ => return false,
    }
    // `Player.cs:45863..45893` — `NetMessage.SendData(4, -1, -1, null, whoAmI)`.
    app.send_player_identity_push();
    true
}

/// `Player.ItemCheck_TryDestroyingDrones` (`Player.cs:45717-45744`): the
/// Jim's Drone 5451 / Remote Control Car 5738 remotes KILL their owner's
/// live 1020/1105 projectiles mid-swing. The gate is `ownedProjectileCounts
/// [proj] > 0 && controlUseItem && ItemTimeIsZero && !mouseInterface` — NO
/// `itemAnimation > 0` leg (unlike the consumable arms), and the kill does
/// NOT `ApplyItemTime` (the drones are not consumable). `releaseUseItem =
/// false` (`:45729`/`:45743`) keeps the held button from re-arming a use
/// while the remote is held. The use START is refused while the projectile
/// is out (`ItemCheck_CheckCanUse_Inner`, `:52727-52734`) and the shot is
/// suppressed the same way (`:43931-43938`) — so the kill only ever runs
/// inside a swing that started with NO drone out.
///
/// Deviation (ANALYSIS "W4-a6 drones"): the 1020/1105 projectile AI is
/// unported (no `proj_data` row — the spawn seam returns `None`), so in
/// live play the counts never rise and the arm is dormant; the machine is
/// ported 1:1 against the pool state for when the drone AI lands. The
/// `mouseInterface` leg reads `App::mouse_interface_now()` (the `clicks.rs`
/// hover fold — the closed hotbar cells included, `TriggersSet.cs:839-842`).
pub(crate) fn drone_destroy_check(app: &mut App, control_use_item: bool) {
    let held = app.inventory[app.selected];
    let proj = match held.kind {
        5451 => 1020u16,
        5738 => 1105u16,
        _ => return,
    };
    if held.count == 0 {
        return;
    }
    // `:43003-43008` — the dead/CCed player runs UpdateDead, not ItemCheck.
    if app.player.as_ref().is_some_and(|p| p.dead || p.cced()) {
        return;
    }
    // `Player.cs:43257` — the `!JustDroppedAnItem && IsAllowedToHoldItems`
    // head gate wraps `ItemCheck_OwnerOnlyCode`, and the drone arm is called
    // from inside it (`:44005`): no kill on the drop tick. The drop latch is
    // `p.just_dropped_an_item` (`:5207-5208`, cleared at the swing tail
    // `:43748-43751`); `IsAllowedToHoldItems` is cleared only by the mounts
    // 55/56/61 (`Mount.cs:5203,5208`, which also set `noItems`, so their use
    // START is refused by `editing.rs`'s noItems gate) and folds true here.
    if app.player.as_ref().is_some_and(|p| p.just_dropped_an_item) {
        return;
    }
    let owned = app
        .player
        .as_ref()
        .is_some_and(|p| p.owned_projectile_counts[usize::from(proj)] > 0);
    // A01-0065 / `Player.cs:45719` — the gate reads `controlUseItem`, the
    // UI-suppressed effective state (`:24977-24978` zeroes it under the open
    // map, `MinimapFrame.cs:164` under the minimap hover), not raw `mine_down`.
    if !owned || !control_use_item || ticks_of(app.item_time) != 0 || app.mouse_interface_now() {
        return;
    }
    // `:45721-45728`/`:45735-45742` — the 1000-slot scan: every ACTIVE
    // same-kind projectile of this owner dies.
    let owner = app.local_id as u8;
    for i in 0..app.projectiles.slots().len() {
        let p = &app.projectiles.slots()[i];
        if p.active && p.owner == owner && p.kind == proj {
            app.projectiles.kill(i);
        }
    }
    app.mine_released = false; // `releaseUseItem = false`, `:45729`/`:45743`
}

/// The power-up `ItemCheck` machine — called once per tick from
/// `update_editing` beside the boss-spawner block. `press_edge` is the
/// caller's `prev_mine_released && !prev_mine_down` pair (the
/// `recall_item_check` convention). Returns true when it STARTED a use
/// this tick (the caller consumes the tick like the boss arms); a live
/// swing's per-tick grant runs without consuming.
pub(crate) fn powerup_item_check(app: &mut App, press_edge: bool) -> bool {
    let held = app.inventory[app.selected];
    if held.count == 0 {
        // `Player.cs:43234-43238`: a 0-stack slot is `Item.IsAir`
        // (`Item.cs:379-389`) but keeps its type through the swing; it only
        // `TurnToAir`s at the `itemAnimation == 0` head (the
        // `buckets.rs:89-99` fold). Mid-swing the C# cannot re-fire either
        // (`itemTime = itemAnimation`, `:43734`), so the early return is inert.
        if app.swing <= 0.0 && is_powerup(held.kind) {
            app.inventory[app.selected] = crate::item::EMPTY_SLOT;
        }
        return false;
    }
    if !is_powerup(held.kind) {
        return false;
    }
    // `:43003-43008` CCed / the dead player runs UpdateDead, not ItemCheck
    // (the recall machine's gate).
    if app.player.as_ref().is_some_and(|p| p.dead || p.cced()) {
        return false;
    }
    // `Player.cs:43257` — the `ItemCheck_OwnerOnlyCode` head gate
    // `!JustDroppedAnItem && IsAllowedToHoldItems` wraps the whole use ladder
    // (`:44008-44020`): a power-up press on the drop tick starts nothing and
    // grants nothing (the drop key and the use press landing on the same tick
    // is the only window). The latch is `p.just_dropped_an_item` (`:5207-5208`,
    // set with the 10-tick drop animation, cleared when it runs out
    // `:43748-43751`); `IsAllowedToHoldItems` folds true (its only clearing
    // writers are mounts 55/56/61, `Mount.cs:5203,5208`, which also set
    // `noItems` — the shared start refusal in `editing.rs`). The 0-stack
    // air-out above stays outside this gate, as C#'s `:43234-43238` does.
    if app.player.as_ref().is_some_and(|p| p.just_dropped_an_item) {
        return false;
    }
    if ticks_of(app.swing) > 0 {
        run_powerup_arm(app, held);
        return false;
    }
    // A01-0026 / `Player.cs:43143` + `:52704-52707`: the use START also needs
    // `!selectedItemState.HasBufferedChange` and no pending inventory actions
    // (`Main.LocalPlayerHasPendingInventoryActions` — an armed fake cursor
    // only, not a held `mouseItem`; A01-0002).
    if app.mine_down
        && !app.mouse_interface_now()
        && press_edge
        && !crate::app::clicks::local_player_has_pending_inventory_actions(app)
        && !app.selection.has_buffered_change()
    {
        // `ItemCheck_StartActualUse` → `ApplyItemAnimation` (`:52404`) arms
        // `itemAnimation = itemAnimationMax`, then the SAME ItemCheck's
        // `itemAnimation--` (`:43224`) leaves `max - 1` on the press tick;
        // the port's head decay already ran earlier this tick
        // (`start_use_timers`, `editing.rs:601`), so fold that tick here or
        // the swing outlasts the C# cadence by one tick.
        // `itemTime` stays 0 (the `:43246` decrement only runs when > 0), so
        // the grant's `ItemTimeIsZero` leg fires THIS tick — the boss-spawner
        // start shape.
        app.swing_max = crate::item::use_animation_secs_of(held.kind, held.prefix);
        app.swing = (app.swing_max - ONE_TICK_SECS).max(0.0);
        start_swing_extras(app, held.kind);
        app.attack_cd = app.swing_max;
        app.reuse_delay = crate::prefix::prefixed_stats(held.kind, held.prefix)
            .map_or(0.0, |s| s.reuse_delay as f32 * ONE_TICK_SECS);
        // `StartActualUse` never assigns `itemTime` and C# `:43244-43246` only
        // decrements a residual timer; the `ItemCheck_Use*` gates read
        // `ItemTimeIsZero`, so do NOT clear it here: with `item_time` already 0
        // the grant fires THIS tick, with a residual it waits in the
        // per-tick arm until the timer drains.
        run_powerup_arm(app, held);
        app.mine_target = None;
        app.mine_timer = 0.0;
        return true;
    }
    false
}

// ---- witnesses (W4-a6) — compiled and run by `cargo test -p tr-app` ----
//
// The rigs mirror `editing.rs::potion_press_app` / `recall_teleport`'s: the
// flow app's 8x8 air world, the player parked at the centre, the camera on
// the cursor cell, the SILENT listener so the use-sound draws nothing. The
// press edge is armed by one idle frame (`mine_prev_down = false`,
// `mine_released = true`), then `mine_down = true`.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::player::Player;
    use glam::Vec2;
    use tr_core::TILE_PX;

    const SCREEN: Vec2 = Vec2::new(1280.0, 720.0);

    fn rig(kind: u16, count: u32) -> App {
        let mut app = flow_app(None, vec![], vec![]);
        let mut p = Player::spawn(&app.world);
        p.x = 4.0 * TILE_PX;
        p.y = 4.0 * TILE_PX;
        app.player = Some(p);
        app.camera = Vec2::new(4.0 * TILE_PX + 8.0, 4.0 * TILE_PX + 8.0);
        app.mouse_pos = Vec2::new(640.0, 360.0);
        app.audio.set_listener(crate::sound::Listener {
            camera_center: (app.camera.x, app.camera.y),
            sound_volume: 0.0,
            ambient_volume: 1.0,
            quiet_ambient_sounds: false,
            game_menu: false,
            generating_or_loading: false,
            server: false,
        });
        app.inventory[app.selected] = ItemSlot {
            kind,
            name: registry::name(kind),
            count,
            prefix: 0,
        };
        app.mine_down = false;
        app.mine_prev_down = false;
        app.mine_released = true;
        app
    }

    fn tick(app: &mut App) {
        crate::world_sim::editing::update_editing(app, 1.0 / 60.0, SCREEN);
    }

    /// Life Crystal 29: +20 to the permanent base, the effective max and
    /// the live pool; one consumed; the RAW-20 HealLife text.
    #[test]
    fn life_crystal_grants_twenty_and_consumes_one() {
        let mut app = rig(29, 3);
        tick(&mut app); // idle: the press edge arms
        app.mine_down = true;
        tick(&mut app); // the use
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.life_max_base, 120, "statLifeMax += 20");
        assert_eq!(p.max_hp, 120, "statLifeMax2 += 20");
        assert_eq!(p.hp, 120, "statLife += 20");
        assert_eq!(app.inventory[app.selected].count, 2, "one consumed");
        let t = app.combat_texts.iter().find(|t| t.active).expect("heal text");
        assert_eq!(t.text, "20");
        assert_eq!(t.color, crate::combat_text::HEAL_LIFE);
    }

    /// `Player.cs:52404` + `:43224` — `ItemCheck_StartActualUse` arms
    /// `itemAnimation = 30`, then the SAME ItemCheck's `itemAnimation--`
    /// leaves 29 on the press tick (the `start_use_timers` fold,
    /// `editing.rs:601`). The power-up swing must not outlast the C#'s
    /// 30-tick cadence (`:45780`'s `itemAnimation > 0` gate).
    #[test]
    fn powerup_press_tick_consumes_one_swing_tick() {
        let mut app = rig(29, 3);
        tick(&mut app); // idle: the press edge arms
        app.mine_down = true;
        tick(&mut app); // the use
        assert_eq!(
            ticks_of(app.swing),
            29,
            "30 - same-tick itemAnimation-- (:43224)"
        );
        app.mine_down = false;
        for _ in 0..28 {
            tick(&mut app);
        }
        assert_eq!(ticks_of(app.swing), 1, "one animation tick left");
        tick(&mut app);
        assert_eq!(ticks_of(app.swing), 0, "the 30th decrement expired the swing");
    }

    /// Holding LMB grants ONCE per press (the `:43143` press edge), not
    /// every tick — the stack drains by one, not thirty.
    #[test]
    fn holding_lmb_uses_one_crystal_not_every_tick() {
        let mut app = rig(29, 30);
        tick(&mut app);
        app.mine_down = true;
        for _ in 0..120 {
            tick(&mut app);
        }
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.life_max_base, 120, "ONE grant per press");
        assert_eq!(app.inventory[app.selected].count, 29);
    }

    /// The 400 cap: a character already at 400 refuses the grant AND the
    /// consume (the C# `statLifeMax < 400` gate; `itemTimeMax` stays 0).
    #[test]
    fn life_crystal_at_cap_refuses_and_keeps_the_stack() {
        let mut app = rig(29, 3);
        {
            let p = app.player.as_mut().unwrap();
            p.life_max_base = 400;
            p.max_hp = 400;
            p.hp = 400;
        }
        tick(&mut app);
        app.mine_down = true;
        tick(&mut app);
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.life_max_base, 400, "no grant at the cap");
        assert_eq!(app.inventory[app.selected].count, 3, "no consume on refusal");
    }

    /// Fifteen crystals walk 100 → 400 and then stop (the cap).
    #[test]
    fn life_crystals_stop_at_four_hundred() {
        let mut app = rig(29, 20);
        for _ in 0..20 {
            // A fresh press each use: release, two idle frames (the
            // `mine_released` latch lags one frame), press.
            app.mine_down = false;
            tick(&mut app);
            tick(&mut app);
            app.attack_cd = 0.0;
            app.reuse_delay = 0.0;
            app.swing = 0.0;
            // `ApplyItemTime` (`Player.cs:45782`) also re-arms `item_time`;
            // the mid-swing gate reads it zero, so clear it for the next use.
            app.item_time = 0.0;
            app.mine_down = true;
            tick(&mut app);
        }
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.life_max_base, 400, "15 grants then the cap");
        assert_eq!(app.inventory[app.selected].count, 5, "20 - 15");
    }

    /// Mana Crystal 109: +20 to base/effective/live mana, one consumed,
    /// the ManaEffect HealMana text spawned INLINE on the grant tick,
    /// STAR_POWER's "Use" flag fired.
    #[test]
    fn mana_crystal_grants_twenty_and_consumes_one() {
        let mut app = rig(109, 3);
        tick(&mut app);
        app.mine_down = true;
        tick(&mut app);
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.mana_max_base, 40, "statManaMax += 20");
        assert_eq!(p.mana_max, 40, "statManaMax2 += 20");
        // `Player.statMana` has no initializer (`Player.cs:1914`) and the ctor
        // only sets `statManaMax = 20` (`:56802`): a fresh character starts at
        // 0 mana, so the crystal's raw +20 (`:45281`) lands on 20.
        assert_eq!(p.mana, 20, "statMana += 20 from the fresh 0");
        assert_eq!(app.inventory[app.selected].count, 2);
        // `Player.cs:45756` -> `ManaEffect` `:4520-4522`: the HealMana
        // `CombatText.NewText` fires inline inside `ItemCheck_UseManaCrystal`
        // on the grant tick (audit 3 c1504), so the text is already in the
        // pool and the next-tick `pending_mana_effect` queue stays empty.
        let t = app
            .combat_texts
            .iter()
            .find(|t| t.active)
            .expect("the inline ManaEffect text");
        assert_eq!(t.text, "20");
        assert_eq!(t.color, crate::combat_text::HEAL_MANA);
        assert_eq!(
            app.player.as_mut().unwrap().take_mana_effect(),
            None,
            "no next-tick queue on the crystal path"
        );
        let star = app.achievements.list.iter().find(|a| a.name == "STAR_POWER").unwrap();
        assert!(star.completed, "HandleSpecialEvent(1) → STAR_POWER");
    }

    /// The 200 mana cap refuses the grant and the consume.
    #[test]
    fn mana_crystal_at_cap_refuses() {
        let mut app = rig(109, 3);
        {
            let p = app.player.as_mut().unwrap();
            p.mana_max_base = 200;
            p.mana_max = 200;
            p.mana = 200;
        }
        tick(&mut app);
        app.mine_down = true;
        tick(&mut app);
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.mana_max_base, 200);
        assert_eq!(app.inventory[app.selected].count, 3, "no consume on refusal");
    }

    /// The permanent mana base survives the per-tick `statManaMax2` rebase
    /// (`ResetEffects` `:18490`) — the crystal's +20 is not wiped next tick.
    #[test]
    fn mana_crystal_base_survives_the_rebase() {
        let mut app = rig(109, 3);
        tick(&mut app);
        app.mine_down = true;
        tick(&mut app);
        let p = app.player.as_mut().unwrap();
        p.update(&app.world, crate::player::PlayerInput::default());
        assert_eq!(p.mana_max_base, 40, "the permanent cap persists");
        assert_eq!(p.mana_max, 40, "the rebase reads the grown base");
    }

    /// Life Fruit 1291: +5 to base/effective/live life at the 400 gate,
    /// one consumed, the RAW-5 heal text, GET_A_LIFE's "Use" flag.
    #[test]
    fn life_fruit_grants_five_at_four_hundred() {
        let mut app = rig(1291, 3);
        {
            let p = app.player.as_mut().unwrap();
            p.life_max_base = 400;
            p.max_hp = 400;
            p.hp = 400;
        }
        tick(&mut app);
        app.mine_down = true;
        tick(&mut app);
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.life_max_base, 405, "statLifeMax += 5");
        assert_eq!(p.max_hp, 405);
        assert_eq!(p.hp, 405);
        assert_eq!(app.inventory[app.selected].count, 2);
        let t = app.combat_texts.iter().find(|t| t.active).expect("heal text");
        assert_eq!(t.text, "5");
        let life = app.achievements.list.iter().find(|a| a.name == "GET_A_LIFE").unwrap();
        assert!(life.completed, "HandleSpecialEvent(2) → GET_A_LIFE");
    }

    /// Life Fruit below 400 refuses (the `statLifeMax >= 400` gate) — no
    /// grant, no consume.
    #[test]
    fn life_fruit_below_four_hundred_refuses() {
        let mut app = rig(1291, 3);
        tick(&mut app);
        app.mine_down = true;
        tick(&mut app);
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.life_max_base, 100, "no grant below 400");
        assert_eq!(app.inventory[app.selected].count, 3, "no consume on refusal");
    }

    /// Life Fruit at 500 refuses (the `statLifeMax < 500` gate).
    #[test]
    fn life_fruit_at_five_hundred_refuses() {
        let mut app = rig(1291, 3);
        {
            let p = app.player.as_mut().unwrap();
            p.life_max_base = 500;
            p.max_hp = 500;
            p.hp = 500;
        }
        tick(&mut app);
        app.mine_down = true;
        tick(&mut app);
        assert_eq!(app.player.as_ref().unwrap().life_max_base, 500);
        assert_eq!(app.inventory[app.selected].count, 3);
    }

    /// Twenty fruits walk 400 → 500 and then stop.
    #[test]
    fn life_fruits_stop_at_five_hundred() {
        let mut app = rig(1291, 25);
        {
            let p = app.player.as_mut().unwrap();
            p.life_max_base = 400;
            p.max_hp = 400;
            p.hp = 400;
        }
        for _ in 0..25 {
            app.mine_down = false;
            tick(&mut app);
            tick(&mut app); // the `mine_released` latch arms on the 2nd idle
            app.attack_cd = 0.0;
            app.reuse_delay = 0.0;
            app.swing = 0.0;
            app.item_time = 0.0; // `ApplyItemTime` re-arm (`Player.cs:45766`)
            app.mine_down = true;
            tick(&mut app);
        }
        assert_eq!(app.player.as_ref().unwrap().life_max_base, 500);
        assert_eq!(app.inventory[app.selected].count, 5, "25 - 20");
    }

    /// Demon Heart 3335 in expert mode: extraAccessory flips true, one
    /// consumed (the 6th accessory slot unlock).
    #[test]
    fn demon_heart_unlocks_the_extra_slot_in_expert() {
        let mut app = rig(3335, 2);
        app.player.as_mut().unwrap().buffs.expert_mode = true;
        tick(&mut app);
        app.mine_down = true;
        tick(&mut app);
        assert!(app.player.as_ref().unwrap().extra_accessory);
        assert_eq!(app.inventory[app.selected].count, 1);
    }

    /// Demon Heart outside expert mode refuses the use START
    /// (`:52711-52714`) — no swing, no grant, no consume.
    #[test]
    fn demon_heart_outside_expert_refuses() {
        let mut app = rig(3335, 2);
        tick(&mut app);
        app.mine_down = true;
        tick(&mut app);
        assert!(!app.player.as_ref().unwrap().extra_accessory);
        assert_eq!(app.inventory[app.selected].count, 2, "no consume");
        assert_eq!(app.swing, 0.0, "no swing on the refused start");
    }

    /// A second Demon Heart refuses (extraAccessory already set) — the
    /// stack keeps its remainder AND the START refuses (no swing — g87's
    /// `w4_g87_a_used_demon_heart_refuses_the_start` pin, kept on the
    /// surviving arm per research/263 §6.5).
    #[test]
    fn a_second_demon_heart_refuses() {
        let mut app = rig(3335, 2);
        app.player.as_mut().unwrap().buffs.expert_mode = true;
        tick(&mut app);
        app.mine_down = true;
        tick(&mut app);
        assert_eq!(app.inventory[app.selected].count, 1);
        assert!(app.swing > 0.0, "the first press armed the swing");
        // Release + re-press with the flag already set. The `mine_released`
        // latch lags one frame (`editing.rs:2697-2699`), so the press edge
        // arms on the SECOND idle tick (`:793-794`, `:930`).
        app.mine_down = false;
        tick(&mut app);
        tick(&mut app);
        assert!(app.mine_released, "the press edge is armed");
        app.attack_cd = 0.0;
        app.reuse_delay = 0.0;
        app.swing = 0.0;
        app.mine_down = true;
        tick(&mut app);
        assert_eq!(app.inventory[app.selected].count, 1, "the second refuses");
        assert_eq!(app.swing, 0.0, "the used heart refuses the START (`:52711`)");
    }

    /// W4-g87 keep-one (research/263 §6.5) — the RNG census on the surviving
    /// a6 machine: the Demon Heart + Pet License uses draw NOTHING on the
    /// UpdatePlayers stream (the C# arms make no rand call; the muted sound
    /// draws nothing either). The Minecart Powerup's Mech `Prefix(-1)` rides
    /// UpdatePlayers (the use's swap) but the Mech is NON-prefixable, so it
    /// draws nothing either — and the muted pickup chime draws nothing.
    /// The ApplyItemTime 30-tick cadence pins ride along (`:45668`/`:45678`).
    ///
    /// a08-pw01-1: the Demon Heart (3335) and the Minecart Powerup (5289) are
    /// NOT `crate::powerups::is_powerup` kinds — `update_editing` drives them
    /// through `permanent_upgrades` (`editing.rs:2948`/`:2951`); the Pet
    /// License (4829) rides the `powerups` seam (`editing.rs:2973`). The
    /// witness therefore enters through the real `update_editing` tick (the
    /// `rig` arms the press edge: `mine_released = true`, `mine_prev_down =
    /// false`), so every kind takes its production arm.
    #[test]
    fn w4_g87_the_demon_heart_and_license_draw_no_updateplayers() {
        let mut app = rig(3335, 1);
        app.player.as_mut().unwrap().buffs.expert_mode = true;
        *app.rngs.stream(crate::app::RngKey::UpdatePlayers) = tr_core::UnifiedRandom::new(0x687);
        app.mine_down = true;
        tick(&mut app);
        assert_eq!(
            ticks_of(app.swing),
            29,
            "30 - same-tick itemAnimation-- (:43224)"
        );
        assert_eq!(
            ticks_of(app.item_time),
            29,
            "last stack: itemTime = itemAnimation (:43732-43735)"
        );
        assert_eq!(
            app.rngs.stream(crate::app::RngKey::UpdatePlayers).clone(),
            tr_core::UnifiedRandom::new(0x687),
            "the Demon Heart use draws nothing on UpdatePlayers"
        );
        // A NON-last heart keeps ApplyItemTime's full useTime 30 (the
        // `item.stack <= 0` clamp does not run).
        let mut heart2 = rig(3335, 2);
        heart2.player.as_mut().unwrap().buffs.expert_mode = true;
        heart2.mine_down = true;
        tick(&mut heart2);
        assert_eq!(
            ticks_of(heart2.item_time),
            30,
            "stack left: itemTime = useTime 30"
        );

        let mut lic = rig(4829, 1);
        *lic.rngs.stream(crate::app::RngKey::UpdatePlayers) = tr_core::UnifiedRandom::new(0x687);
        lic.mine_down = true;
        tick(&mut lic);
        assert!(ticks_of(lic.swing) > 0, "the license use starts");
        assert_eq!(
            lic.rngs.stream(crate::app::RngKey::UpdatePlayers).clone(),
            tr_core::UnifiedRandom::new(0x687),
            "the license use draws nothing on UpdatePlayers"
        );

        let mut cart = rig(5289, 1);
        *cart.rngs.stream(crate::app::RngKey::UpdatePlayers) = tr_core::UnifiedRandom::new(0x687);
        cart.mine_down = true;
        tick(&mut cart);
        assert_eq!(
            ticks_of(cart.swing),
            29,
            "30 - same-tick itemAnimation-- (:43224)"
        );
        assert_eq!(
            cart.rngs.stream(crate::app::RngKey::UpdatePlayers).clone(),
            tr_core::UnifiedRandom::new(0x687),
            "the non-prefixable Mech + the muted chime draw nothing"
        );
    }

    /// Minecart Powerup 5289: unlockedSuperCart flips true and the Minecart
    /// Mech 3353 lands in the inventory (QuickSpawnItem → GetItem); one
    /// powerup consumed.
    #[test]
    fn minecart_powerup_unlocks_and_grants_the_mech() {
        let mut app = rig(5289, 2);
        tick(&mut app);
        app.mine_down = true;
        tick(&mut app);
        assert!(app.player.as_ref().unwrap().unlocked_super_cart);
        assert_eq!(app.inventory[app.selected].count, 1, "one consumed");
        let mech = app
            .inventory
            .iter()
            .find(|s| s.kind == 3353)
            .expect("the Minecart Mech granted");
        assert_eq!(mech.count, 1);
    }

    /// The minecart powerup has NO flag gate (`:45676` — only the crystal
    /// arms carry one): a second use grants a SECOND mech (the stack
    /// merges) while the unlock flag stays true.
    #[test]
    fn a_second_minecart_powerup_grants_another_mech() {
        let mut app = rig(5289, 2);
        tick(&mut app);
        app.mine_down = true;
        tick(&mut app);
        app.mine_down = false;
        tick(&mut app);
        tick(&mut app); // the `mine_released` latch arms on the 2nd idle
        app.attack_cd = 0.0;
        app.reuse_delay = 0.0;
        app.swing = 0.0;
        app.item_time = 0.0; // `ApplyItemTime` re-arm (`Player.cs:45678`)
        app.mine_down = true;
        tick(&mut app);
        assert_eq!(app.inventory[app.selected].count, 0, "both consumed");
        let mech = app.inventory.iter().find(|s| s.kind == 3353).unwrap();
        assert_eq!(mech.count, 2, "the second use grants again");
    }

    /// The QuickSpawnItem overflow leg (`GetOrDropItem` `:7183-7186`): a
    /// full inventory with no vault spawns the mech as a world drop at the
    /// player's centre instead of losing it.
    #[test]
    fn minecart_powerup_overflow_spawns_a_world_drop() {
        let mut app = rig(5289, 1);
        // Fill every OTHER slot to its cap — no merge, no empty slot.
        let full = crate::registry::max_stack(9);
        for i in 0..app.inventory.len() {
            if i != app.selected {
                app.inventory[i] = ItemSlot { kind: 9, name: registry::name(9), count: full, prefix: 0 };
            }
        }
        tick(&mut app);
        app.mine_down = true;
        tick(&mut app);
        assert!(app.player.as_ref().unwrap().unlocked_super_cart);
        assert!(
            app.items.iter().any(|d| d.kind == 3353 && d.count == 1),
            "the overflow mech rides a world drop"
        );
    }

    /// Artisan Loaf 5326: ateArtisanBread flips true (the +4 crafting
    /// reach), one consumed.
    #[test]
    fn artisan_loaf_sets_the_reach_flag() {
        let mut app = rig(5326, 2);
        tick(&mut app);
        app.mine_down = true;
        tick(&mut app);
        assert!(app.player.as_ref().unwrap().ate_artisan_bread);
        assert_eq!(app.inventory[app.selected].count, 1);
    }

    /// A second Artisan Loaf refuses the grant AND the consume (the
    /// `!ateArtisanBread` gate `:45690`).
    #[test]
    fn a_second_artisan_loaf_refuses() {
        let mut app = rig(5326, 2);
        tick(&mut app);
        app.mine_down = true;
        tick(&mut app);
        assert_eq!(app.inventory[app.selected].count, 1);
        assert!(app.swing > 0.0, "the first press armed the swing");
        // The `mine_released` latch lags one frame (`editing.rs:2697-2699`):
        // the press edge arms on the SECOND idle tick, not the first.
        app.mine_down = false;
        tick(&mut app);
        tick(&mut app);
        assert!(app.mine_released, "the press edge is armed");
        app.attack_cd = 0.0;
        app.reuse_delay = 0.0;
        app.swing = 0.0;
        app.mine_down = true;
        tick(&mut app);
        assert_eq!(app.inventory[app.selected].count, 1, "the second refuses");
        // The START is NOT refused (`:52711` only gates the Demon Heart); the
        // `!ateArtisanBread` leg (`:45690`) refuses the GRANT inside the swing.
        assert!(app.swing > 0.0, "the used loaf still starts the use (`:45690`)");
    }

    /// Combat Book 4382: the world flag flips, the World-colour chat line
    /// prints, one consumed (`:45796-45803`).
    #[test]
    fn combat_book_sets_the_world_flag_and_chats() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = rig(4382, 2);
        tick(&mut app);
        app.mine_down = true;
        tick(&mut app);
        assert!(app.world.combat_book_was_used);
        assert_eq!(app.inventory[app.selected].count, 1);
        let line = app.chat.messages.first().expect("the chat line");
        assert_eq!(line.text, crate::lang::text("Misc.CombatBookUsed"));
        assert_eq!(line.color, crate::chat::COLOR_WORLD);
    }

    /// A second Combat Book refuses (the `!NPC.combatBookWasUsed` gate) —
    /// no second chat line, no consume.
    #[test]
    fn a_second_combat_book_refuses() {
        let mut app = rig(4382, 2);
        app.world.combat_book_was_used = true;
        tick(&mut app);
        app.mine_down = true;
        tick(&mut app);
        assert_eq!(app.inventory[app.selected].count, 2, "no consume on refusal");
        assert!(app.chat.messages.is_empty(), "no chat on refusal");
    }

    /// Combat Book Volume Two 5336: its OWN flag (`:45809-45816`) — the
    /// vol.1 flag does not gate it, and it does not set vol.1's.
    #[test]
    fn combat_book_volume_two_sets_its_own_flag() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = rig(5336, 2);
        app.world.combat_book_was_used = true; // vol.1 already used
        tick(&mut app);
        app.mine_down = true;
        tick(&mut app);
        assert!(app.world.combat_book_volume_two_was_used);
        assert_eq!(app.inventory[app.selected].count, 1);
        let line = app.chat.messages.first().expect("the chat line");
        assert_eq!(line.text, crate::lang::text("Misc.CombatBookVolumeTwoUsed"));
        assert_eq!(line.color, crate::chat::COLOR_WORLD);
    }

    /// A second Volume Two refuses (the `!combatBookVolumeTwoWasUsed` gate).
    #[test]
    fn a_second_combat_book_volume_two_refuses() {
        let mut app = rig(5336, 2);
        app.world.combat_book_volume_two_was_used = true;
        tick(&mut app);
        app.mine_down = true;
        tick(&mut app);
        assert_eq!(app.inventory[app.selected].count, 2, "no consume on refusal");
        assert!(app.chat.messages.is_empty());
    }

    /// Torch God's Favor 5043: the unlock flag + the builder-accessory
    /// status slot 11 flip, GAIN_TORCH_GODS_FAVOR completes, the TorchGod
    /// bestiary kill registers, one consumed (`:45698-45715`).
    #[test]
    fn torch_gods_favor_unlocks_the_biome_torches() {
        let mut app = rig(5043, 2);
        // The C# getter's "off" state (`UsingBiomeTorches` false,
        // `Player.cs:3941-3945`): `Player::spawn` already leaves slot 11 at
        // 0, so the pre-write makes the setter's flip observable.
        app.player.as_mut().unwrap().builder_acc_status[11] = 1;
        tick(&mut app);
        app.mine_down = true;
        tick(&mut app);
        let p = app.player.as_ref().unwrap();
        assert!(p.unlocked_biome_torches);
        assert_eq!(p.builder_acc_status[11], 0, "UsingBiomeTorches = true");
        assert!(p.using_biome_torches(), "the getter reads the flipped slot");
        assert_eq!(app.inventory[app.selected].count, 1);
        let torch = app
            .achievements
            .list
            .iter()
            .find(|a| a.name == "GAIN_TORCH_GODS_FAVOR")
            .unwrap();
        assert!(torch.completed, "HandleSpecialEvent(24)");
        assert_eq!(app.bestiary.kills.get_kill_count("TorchGod"), 1);
    }

    /// A second Torch God's Favor refuses (the `!unlockedBiomeTorches`
    /// gate) — no second bestiary kill, no consume.
    #[test]
    fn a_second_torch_gods_favor_refuses() {
        let mut app = rig(5043, 2);
        app.player.as_mut().unwrap().unlocked_biome_torches = true;
        tick(&mut app);
        app.mine_down = true;
        tick(&mut app);
        assert_eq!(app.inventory[app.selected].count, 2, "no consume on refusal");
        assert_eq!(app.bestiary.kills.get_kill_count("TorchGod"), 0);
    }

    /// Peddler's Satchel 5343: the world flag flips, the World-colour chat
    /// line prints, one consumed (`:45840-45855`).
    #[test]
    fn peddlers_satchel_sets_the_world_flag_and_chats() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = rig(5343, 2);
        tick(&mut app);
        app.mine_down = true;
        tick(&mut app);
        assert!(app.world.peddlers_satchel_was_used);
        assert_eq!(app.inventory[app.selected].count, 1);
        let line = app.chat.messages.first().expect("the chat line");
        assert_eq!(line.text, crate::lang::text("Misc.PeddlersSatchelUsed"));
        assert_eq!(line.color, crate::chat::COLOR_WORLD);
    }

    /// A second Peddler's Satchel refuses (the `!peddlersSatchelWasUsed`
    /// gate) — no second chat line, no consume.
    #[test]
    fn a_second_peddlers_satchel_refuses() {
        let mut app = rig(5343, 2);
        app.world.peddlers_satchel_was_used = true;
        tick(&mut app);
        app.mine_down = true;
        tick(&mut app);
        assert_eq!(app.inventory[app.selected].count, 2, "no consume on refusal");
        assert!(app.chat.messages.is_empty());
    }

    /// Cat License 4829: boughtCat flips, the World-colour chat line
    /// prints, one consumed (`:45826-45829`, `NPC.cs:81883-81888`).
    #[test]
    fn cat_license_sets_bought_cat_and_chats() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = rig(4829, 2);
        tick(&mut app);
        app.mine_down = true;
        tick(&mut app);
        assert!(app.world.bought_cat);
        assert!(!app.world.bought_dog);
        assert!(!app.world.bought_bunny);
        assert_eq!(app.inventory[app.selected].count, 1);
        let line = app.chat.messages.first().expect("the chat line");
        assert_eq!(line.text, crate::lang::text("Misc.LicenseCatUsed"));
        assert_eq!(line.color, crate::chat::COLOR_WORLD);
    }

    /// Dog License 4830 and Bunny License 4910 set their OWN flags.
    #[test]
    fn dog_and_bunny_licenses_set_their_own_flags() {
        let mut app = rig(4830, 1);
        tick(&mut app);
        app.mine_down = true;
        tick(&mut app);
        assert!(app.world.bought_dog);
        assert!(!app.world.bought_cat);
        let mut app = rig(4910, 1);
        tick(&mut app);
        app.mine_down = true;
        tick(&mut app);
        assert!(app.world.bought_bunny);
        assert!(!app.world.bought_cat);
        assert!(!app.world.bought_dog);
    }

    /// A bought license with no resident pet refuses (`:45912`'s
    /// `!petBoughtFlag || AnyNPCs(npcType)` gate — the port ships no town
    /// pets, so the exchange is unreachable): no consume, no chat.
    #[test]
    fn a_bought_license_without_a_resident_pet_refuses() {
        let mut app = rig(4829, 2);
        app.world.bought_cat = true;
        tick(&mut app);
        app.mine_down = true;
        tick(&mut app);
        assert_eq!(app.inventory[app.selected].count, 2, "no consume on refusal");
        assert!(app.chat.messages.is_empty(), "no exchange chat");
    }

    /// A resident NON-pet NPC does not open the exchange gate — the LIVE
    /// scan matches net ids, not mere liveness (`NPC.cs:91133-91143`;
    /// the g87 closeout `26620538e`'s twin witness, research/138 §11.3).
    #[test]
    fn a_resident_non_pet_does_not_open_the_exchange() {
        let mut app = rig(4829, 2);
        app.world.bought_cat = true;
        let mut npc = crate::npc::Npc::new(crate::npc::NpcKind::Slime, 32.0, 32.0, 1, 0.4);
        npc.hp = 10;
        npc.max_hp = 10;
        app.npcs.push(npc);
        tick(&mut app);
        app.mine_down = true;
        tick(&mut app);
        assert_eq!(
            app.inventory[app.selected].count, 2,
            "a slime is not the cat — the exchange refuses, nothing consumed"
        );
        assert!(app.chat.messages.is_empty(), "no exchange chat on refusal");
        // g87's kept pin (research/263 §6.5): no ApplyItemTime on refusal.
        assert_eq!(ticks_of(app.item_time), 0, "no ApplyItemTime on refusal");
    }

    // W4-f43b: the exchange legs are REACHABLE — the g10 kinds carry
    // 637/638/656 and the else-arm dispatches to f43's wired
    // `exchange_resident_pet` (research/138 §12.2's contract, leg 3). The
    // refusal witnesses above still hold (no resident / a non-pet); the
    // positive Success/Fail pair lands below.

    /// W4-f43b — the Success leg (`NPC.cs:81889-81891`): a bought license
    /// with a resident TownCat rerolls the variation (the ≤100-draw
    /// `Main.rand.Next(6)` on `RngKey::UpdatePlayers`), heals to full,
    /// re-names on the genRand alias and posts `Misc.PetExchangeSuccess`;
    /// one consumed (`:45914` — the C# consumes either way).
    #[test]
    fn a_resident_cat_exchanges_with_the_success_chat() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = rig(4829, 2);
        app.world.bought_cat = true;
        let mut cat = crate::npc::Npc::new(crate::npc::NpcKind::TownCat, 32.0, 32.0, 1, 0.0);
        cat.hp = 10; // hurt — the exchange heals (`NPC.cs:81929`)
        cat.variation_index = 0;
        app.npcs.push(cat);
        // Pin the roll stream so a change is immediate when the exchange is
        // the first draw: walk seeds until one answers != 0. The ≤100-draw
        // reroll cap (`NPC.cs:81920`) guarantees a change regardless of any
        // preceding use-context draws — the probability all 100 repeat the
        // old index is (1/6)^100, so the Success leg is certain; the pin
        // just makes the common case a single draw.
        let mut seed = 1i32;
        while tr_core::UnifiedRandom::new(seed).next_max(6) == 0 {
            seed += 1;
        }
        *app.rngs.stream(crate::app::RngKey::UpdatePlayers) = tr_core::UnifiedRandom::new(seed);
        tick(&mut app);
        app.mine_down = true;
        tick(&mut app);
        assert_eq!(app.inventory[app.selected].count, 1, "one consumed");
        let line = app.chat.messages.first().expect("the exchange chat");
        assert_eq!(line.text, crate::lang::text("Misc.PetExchangeSuccess"));
        assert_eq!(line.color, crate::chat::COLOR_WORLD);
        let cat = &app.npcs[0];
        assert_ne!(cat.variation_index, 0, "the reroll changed the variation");
        assert_eq!(cat.hp, cat.max_hp, "life = lifeMax (:81929)");
        assert!(app.world.bought_cat, "no flag re-raise");
    }

    /// W4-f43b — the Fail leg (`NPC.cs:81893-81896`): a resident Cat whose
    /// every reroll draw repeats the old index (`NPC.cs:81920-81927`, the
    /// ≤100-draw loop) posts `Misc.PetExchangeFail` and STILL consumes one —
    /// never a silent consume (the g87 closeout's fold, research/138 §11.3).
    /// A seeded `Main.rand` stream cannot repeat the old variation 100 times
    /// ((1/6)^100), so the witness injects the failed exchange result at the
    /// arm seam; the legacy-profile slime witness below pins the same
    /// `RerollVariation == false` result against the real
    /// `exchange_resident_pet` (`Profiles.cs:83-86`).
    #[test]
    fn a_cat_license_exchange_fail_chats_and_consumes_one() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = rig(4829, 2);
        app.world.bought_cat = true;
        let mut cat = crate::npc::Npc::new(crate::npc::NpcKind::TownCat, 32.0, 32.0, 1, 0.0);
        cat.hp = 10;
        cat.variation_index = 0;
        app.npcs.push(cat);
        let held = app.inventory[app.selected];
        app.swing = ONE_TICK_SECS;
        app.item_time = 0.0;
        assert!(
            run_powerup_arm_with(&mut app, held, |_, _| false),
            "the failed exchange still completes the use"
        );
        assert_eq!(ticks_of(app.item_time), 45, "ApplyItemTime (:45914) ran");
        assert_eq!(app.inventory[app.selected].count, 1, "one consumed on Fail");
        let line = app.chat.messages.first().expect("the exchange chat");
        assert_eq!(line.text, crate::lang::text("Misc.PetExchangeFail"));
        assert_eq!(line.color, crate::chat::COLOR_WORLD);
        assert!(app.world.bought_cat, "no flag re-raise");
        assert_eq!(app.npcs[0].variation_index, 0, "the variation is unchanged");
        assert_eq!(app.npcs[0].hp, 10, "no heal on failure");
    }

    /// W4-f43b — the Fail leg's legacy-profile half (`NPC.cs:81893-81896`):
    /// a resident TOWN SLIME at variation 0 has a LegacyNPCProfile whose
    /// RollVariation is the constant 0 (`Profiles.cs:83-86`) — the exchange
    /// fails with ZERO draws and no heal. (The slime's own license does not
    /// exist; the cat license's scan targets 637 only, so this witness
    /// drives `exchange_resident_pet` directly for the slime; the cat-license
    /// Fail chat + consume-on-Fail ride the injected-result witness above.)
    #[test]
    fn a_legacy_slime_exchange_fails_without_a_draw() {
        let mut app = rig(4829, 1);
        let mut slime =
            crate::npc::Npc::new(crate::npc::NpcKind::TownSlimeBlue, 32.0, 32.0, 1, 0.0);
        slime.hp = 5;
        slime.variation_index = 0;
        app.npcs.push(slime);
        let before = app.rngs.stream(crate::app::RngKey::UpdatePlayers).clone();
        let ok = crate::town_arrival_pets::exchange_resident_pet(
            &mut app.npcs,
            670,
            app.rngs.stream(crate::app::RngKey::UpdatePlayers),
            None,
        );
        assert!(!ok, "the constant-0 roll never changes index 0");
        assert_eq!(
            *app.rngs.stream(crate::app::RngKey::UpdatePlayers),
            before,
            "the LegacyNPCProfile draws NOTHING"
        );
        assert_eq!(app.npcs[0].variation_index, 0);
        assert_eq!(app.npcs[0].hp, 5, "no heal on failure");
    }

    /// The six shimmer permanents each set their OWN flag and consume one
    /// (`:45857-45895`): 5337 aegis crystal, 5338 aegis fruit, 5339 arcane
    /// crystal, 5340 galaxy pearl (the luck-state field), 5341 gummy worm,
    /// 5342 ambrosia.
    #[test]
    fn the_shimmer_permanents_set_their_flags() {
        for (kind, check) in [
            (5337u16, 0),
            (5338, 1),
            (5339, 2),
            (5340, 3),
            (5341, 4),
            (5342, 5),
        ] {
            let mut app = rig(kind, 2);
            tick(&mut app);
            app.mine_down = true;
            tick(&mut app);
            let p = app.player.as_ref().unwrap();
            let flags = [
                p.used_aegis_crystal,
                p.used_aegis_fruit,
                p.used_arcane_crystal,
                p.used_galaxy_pearl,
                p.used_gummy_worm,
                p.used_ambrosia,
            ];
            assert!(flags[check], "kind {kind} sets flag {check}");
            assert_eq!(
                flags.iter().filter(|f| **f).count(),
                1,
                "kind {kind} sets ONLY its own flag"
            );
            assert_eq!(app.inventory[app.selected].count, 1, "one consumed");
        }
    }

    /// A second shimmer permanent refuses (its `!used*` gate) — no consume.
    #[test]
    fn a_second_shimmer_permanent_refuses() {
        let mut app = rig(5337, 2);
        app.player.as_mut().unwrap().used_aegis_crystal = true;
        tick(&mut app);
        app.mine_down = true;
        tick(&mut app);
        assert_eq!(app.inventory[app.selected].count, 2, "no consume on refusal");
    }

    /// The Aegis Fruit's +4 defense + the Ambrosia speed triple land in the
    /// per-tick equip pass (`UpdatePermanentBoosters`, `:12934-12950`) and
    /// SURVIVE the next tick's ResetEffects (the permanents re-apply).
    #[test]
    fn aegis_fruit_and_ambrosia_boosters_apply_every_tick() {
        let mut app = rig(29, 1); // any held item; the flags drive the pass
        {
            let p = app.player.as_mut().unwrap();
            p.used_aegis_fruit = true;
            p.used_ambrosia = true;
        }
        tick(&mut app);
        {
            let p = app.player.as_mut().unwrap();
            p.update(&app.world, crate::player::PlayerInput::default());
            assert_eq!(p.stat_defense, 4, "the +4 defense");
            assert!((p.pick_speed_bonus - 0.05).abs() < 1e-6);
            assert!((p.tile_speed_bonus - 0.05).abs() < 1e-6);
            assert!((p.wall_speed_bonus - 0.05).abs() < 1e-6);
            // A second pass re-applies from the reset base (no stacking).
            p.update(&app.world, crate::player::PlayerInput::default());
            assert_eq!(p.stat_defense, 4, "no double-apply");
        }
    }

    /// The Galaxy Pearl's +0.03 luck rides `RecalculateLuck`
    /// (`luck.rs:201-203`) once the flag is set — the use latches the
    /// Player field, `update_luck` mirrors it into the LuckState consumer.
    #[test]
    fn galaxy_permanent_luck_rides_the_recalculation() {
        let mut app = rig(5340, 1);
        tick(&mut app);
        app.mine_down = true;
        tick(&mut app);
        let p = app.player.as_mut().unwrap();
        assert!(p.used_galaxy_pearl, "the Player field is the owner");
        p.update(&app.world, crate::player::PlayerInput::default());
        assert!(p.luck_state.used_galaxy_pearl, "the mirror seeds the state");
        assert!((p.luck_state.luck - 0.03).abs() < 1e-6, "the +0.03 row");
    }

    /// W4-a6 — the TRAINING_DAY hook (`Player.cs:25876-25879`): BOTH world
    /// book flags standing fires progression 40 through the player pass
    /// (the g90 lane-7 consumer); one book alone fires nothing.
    #[test]
    fn both_combat_books_fire_training_day() {
        let mut app = rig(2, 1); // any non-powerup held item
        app.world.combat_book_was_used = true;
        crate::world_sim::player::update_player(&mut app, 1.0 / 60.0);
        let training = |app: &App| {
            app.achievements
                .list
                .iter()
                .find(|a| a.name == "TRAINING_DAY")
                .unwrap()
                .completed
        };
        assert!(!training(&app), "one book alone fires nothing");
        app.world.combat_book_volume_two_was_used = true;
        crate::world_sim::player::update_player(&mut app, 1.0 / 60.0);
        assert!(training(&app), "the pair completes TRAINING_DAY (`:25878`)");
    }

    /// Plant a live owned projectile of `kind` in the pool + arm the count
    /// cache (the 1020/1105 drone AI is unported — the spawn seam returns
    /// None, so the witnesses drive the pool state directly).
    fn plant_drone(app: &mut App, kind: u16) {
        let slot = app
            .projectiles
            .slots_mut()
            .iter_mut()
            .find(|p| !p.active)
            .expect("a free slot");
        slot.active = true;
        slot.kind = kind;
        slot.owner = app.local_id as u8;
        slot.time_left = 3600;
        app.player.as_mut().unwrap().owned_projectile_counts[usize::from(kind)] = 1;
    }

    /// Jim's Drone 5451 with a live 1020: the mid-swing kill fires
    /// (`:45719-45729`) — the projectile dies, `mine_released` clears, the
    /// stack is untouched (the remote is not consumable).
    #[test]
    fn jims_drone_kills_the_live_drone_mid_swing() {
        let mut app = rig(5451, 1);
        plant_drone(&mut app, 1020);
        app.mine_down = true;
        app.item_time = 0.0;
        tick(&mut app);
        assert!(
            !app.projectiles.slots().iter().any(|p| p.active && p.kind == 1020),
            "the drone dies"
        );
        assert!(!app.mine_released, "releaseUseItem = false");
        assert_eq!(app.inventory[app.selected].count, 1, "no consume");
    }

    /// Remote Control Car 5738 with a live 1105: the same kill
    /// (`:45731-45743`).
    #[test]
    fn remote_control_car_kills_the_live_car_mid_swing() {
        let mut app = rig(5738, 1);
        plant_drone(&mut app, 1105);
        app.mine_down = true;
        app.item_time = 0.0;
        tick(&mut app);
        assert!(
            !app.projectiles.slots().iter().any(|p| p.active && p.kind == 1105),
            "the car dies"
        );
        assert!(!app.mine_released);
        assert_eq!(app.inventory[app.selected].count, 1, "no consume");
    }

    /// The kill gate needs `controlUseItem` — a released button does not
    /// destroy (`:45719`).
    #[test]
    fn the_drone_kill_needs_the_button_held() {
        let mut app = rig(5451, 1);
        plant_drone(&mut app, 1020);
        app.mine_down = false;
        app.item_time = 0.0;
        tick(&mut app);
        assert!(
            app.projectiles.slots().iter().any(|p| p.active && p.kind == 1020),
            "no kill without controlUseItem"
        );
    }

    /// The kill gate needs `ItemTimeIsZero` — a live action cadence does
    /// not destroy (`:45719`).
    #[test]
    fn the_drone_kill_waits_for_item_time_zero() {
        let mut app = rig(5451, 1);
        plant_drone(&mut app, 1020);
        app.mine_down = true;
        app.item_time = 0.5; // 30 ticks of cadence left
        tick(&mut app);
        assert!(
            app.projectiles.slots().iter().any(|p| p.active && p.kind == 1020),
            "no kill while itemTime > 0"
        );
    }

    /// Another owner's drone survives — the scan is `owner == whoAmI`
    /// (`:45724`).
    #[test]
    fn the_drone_kill_spares_other_owners() {
        let mut app = rig(5451, 1);
        plant_drone(&mut app, 1020);
        // A second 1020 owned by player 1.
        let slot = app
            .projectiles
            .slots_mut()
            .iter_mut()
            .find(|p| !p.active)
            .expect("a free slot");
        slot.active = true;
        slot.kind = 1020;
        slot.owner = 1;
        slot.time_left = 3600;
        app.mine_down = true;
        app.item_time = 0.0;
        tick(&mut app);
        assert!(
            app.projectiles
                .slots()
                .iter()
                .any(|p| p.active && p.kind == 1020 && p.owner == 1),
            "the other owner's drone lives"
        );
    }

    /// The use START is refused while the drone is out
    /// (`ItemCheck_CheckCanUse_Inner`, `:52727-52730`) — no swing arms.
    #[test]
    fn jims_drone_use_start_refuses_while_the_drone_is_out() {
        let mut app = rig(5451, 1);
        plant_drone(&mut app, 1020);
        tick(&mut app); // idle: the press edge arms
        app.mine_down = true;
        tick(&mut app);
        // The destroy arm kills the drone (mine_down + item_time 0), but
        // the use START never armed a swing — the refusal ran first.
        assert_eq!(app.swing, 0.0, "no swing on the refused start");
        assert_eq!(app.inventory[app.selected].count, 1, "no consume");
    }

    /// A01-0026 / `Player.cs:43143` + `:52704-52707`: the power-up use START
    /// is refused while a hotbar switch is buffered (`!HasBufferedChange`) or
    /// a fake cursor is armed (`LocalPlayerHasPendingInventoryActions`); a
    /// held mouseItem is not a veto (A01-0002). Once the veto clears the very
    /// next press tick grants.
    #[test]
    fn a01_0026_powerup_start_refuses_buffered_change_and_pending_inventory() {
        // Buffered hotbar switch.
        let mut app = rig(5326, 2); // Artisan Loaf
        tick(&mut app); // idle: the press edge arms
        assert!(app.selection.select(app.selected, 5, false), "buffers slot 5");
        assert!(app.selection.has_buffered_change());
        app.mine_down = true;
        tick(&mut app);
        assert_eq!(
            app.inventory[app.selected].count, 2,
            "no use while the selection switch is buffered (:43143)"
        );
        assert_eq!(app.swing, 0.0, "no swing starts");
        assert!(!app.player.as_ref().unwrap().ate_artisan_bread, "no grant");
        app.selection.buffered = -1;
        app.mine_prev_down = false;
        tick(&mut app);
        assert_eq!(
            app.inventory[app.selected].count, 1,
            "the clear veto lets the power-up start"
        );
        assert!(app.player.as_ref().unwrap().ate_artisan_bread);
        // Armed fake cursor (pending inventory actions).
        let mut app = rig(5326, 2);
        tick(&mut app);
        app.fake_cursor.add(99, 1, 0);
        app.mine_down = true;
        tick(&mut app);
        assert_eq!(
            app.inventory[app.selected].count, 2,
            "no use while a fake cursor is armed (:52704-52707)"
        );
        assert_eq!(app.swing, 0.0);
        assert!(!app.player.as_ref().unwrap().ate_artisan_bread);
        app.fake_cursor.reset();
        app.mine_prev_down = false;
        tick(&mut app);
        assert_eq!(
            app.inventory[app.selected].count, 1,
            "an empty cursor lets the power-up through"
        );
        // Held mouseItem is NOT a pending action (A01-0002).
        let mut app = rig(5326, 2);
        tick(&mut app);
        app.mouse_item = ItemSlot {
            kind: 2,
            name: "Stone Block",
            count: 1,
            prefix: 0,
        };
        app.mine_down = true;
        tick(&mut app);
        assert_eq!(
            app.inventory[app.selected].count, 1,
            "a held mouseItem does not gate the power-up (A01-0002)"
        );
    }

    /// A01-0065 / `Player.cs:45719`: the drone kill reads the effective
    /// `controlUseItem` (zeroed while the fullscreen map is open,
    /// `Player.cs:24977-24978`), not the raw physical `mine_down`.
    #[test]
    fn a01_0065_drone_kill_uses_ui_suppressed_control_use_item() {
        let mut app = rig(5451, 1);
        plant_drone(&mut app, 1020);
        let mut map = crate::map::WorldMap::new(&app.world);
        map.open = true;
        app.map = Some(map);
        app.mine_down = true; // raw button held under the open map
        app.item_time = 0.0;
        tick(&mut app);
        assert!(
            app.projectiles.slots().iter().any(|p| p.active && p.kind == 1020),
            "map open zeroes controlUseItem: no kill on raw mine_down"
        );
        assert!(app.mine_released, "releaseUseItem latch untouched");
        app.map.as_mut().unwrap().open = false;
        app.mine_prev_down = false;
        tick(&mut app);
        assert!(
            !app.projectiles.slots().iter().any(|p| p.active && p.kind == 1020),
            "with the map closed the kill fires"
        );
        assert!(!app.mine_released, "releaseUseItem = false");
    }

    // ---- A05 fix7 batch md-51 (C0350-C0354): power-up net arms ----

    /// A fresh localhost server with one raw client attached as this app's
    /// `NetRole::Client` (the `journey_clicks`/`net_apply` shape).
    fn attach_client(app: &mut App) -> crate::net::Server {
        let server = crate::net::Server::start(0, String::new()).expect("server");
        let raw = crate::net::Client::connect(&server.addr().to_string()).expect("connect");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while server.client_count() < 1 && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(server.client_count(), 1, "client connected");
        let id = server.slot_ids()[0];
        server.set_state(id, crate::net::slot_state::IN_WORLD);
        app.net = crate::app::NetRole::Client(raw);
        app.local_id = id;
        server
    }

    /// A localhost server as this app's `NetRole::Host` with one raw client
    /// that receives the host broadcasts.
    fn attach_host(app: &mut App) -> crate::net::Client {
        let server = crate::net::Server::start(0, String::new()).expect("server");
        let raw = crate::net::Client::connect(&server.addr().to_string()).expect("connect");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while server.client_count() < 1 && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(server.client_count(), 1, "client connected");
        let id = server.slot_ids()[0];
        server.set_state(id, crate::net::slot_state::IN_WORLD);
        app.net = crate::app::NetRole::Host(server);
        raw
    }

    /// Wait (≤5 s) for a `C2s` frame matching `pred` on the server.
    fn recv_c2s(server: &crate::net::Server, mut pred: impl FnMut(&crate::net::C2s) -> bool) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            assert!(!left.is_zero(), "expected C2S frame did not arrive");
            match server.events.recv_timeout(left) {
                Ok(crate::net::ServerEvent::Frame { msg, .. }) if pred(&msg) => return,
                Ok(_) => {}
                Err(_) => panic!("expected C2S frame did not arrive"),
            }
        }
    }

    /// Wait (≤5 s) for an `S2c` frame matching `pred` on the raw client.
    fn recv_s2c(
        client: &crate::net::Client,
        mut pred: impl FnMut(&crate::net::S2c) -> bool,
    ) -> Vec<crate::net::S2c> {
        let mut seen = Vec::new();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            assert!(
                !left.is_zero(),
                "expected S2C frame did not arrive; seen ids: {:?}",
                seen.iter().map(|m: &crate::net::S2c| m.msg_id()).collect::<Vec<_>>()
            );
            match client.events.recv_timeout(left) {
                Ok(crate::net::ClientEvent::Frame(msg)) => {
                    let hit = pred(&msg);
                    seen.push(msg);
                    if hit {
                        return seen;
                    }
                }
                Ok(_) => {}
                Err(_) => panic!("expected S2C frame did not arrive"),
            }
        }
    }

    /// Run the arm directly with the swing gate open (the
    /// `a_cat_license_exchange_fail_chats_and_consumes_one` shape).
    fn fire_arm(app: &mut App) -> bool {
        let held = app.inventory[app.selected];
        app.swing = ONE_TICK_SECS;
        app.item_time = 0.0;
        run_powerup_arm_with(app, held, |_, _| false)
    }

    /// C0350 / `Player.cs:45690-45695`: Artisan Loaf sets the flag AND sends
    /// `4 PlayerInfo` (flags3 bit 6) — a client pushes `C2s::PlayerInfo` to
    /// the server; a host broadcasts `S2c::PlayerInfo` to its clients.
    #[test]
    fn a5_c0350_artisan_loaf_pushes_player_info() {
        let mut app = rig(5326, 2);
        let server = attach_client(&mut app);
        assert!(fire_arm(&mut app));
        assert!(app.player.as_ref().unwrap().ate_artisan_bread);
        assert_eq!(app.inventory[app.selected].count, 1, "one consumed");
        recv_c2s(&server, |m| {
            matches!(m, crate::net::C2s::PlayerInfo(pi) if pi.flags3.get(6))
        });

        let mut host = rig(5326, 2);
        let raw = attach_host(&mut host);
        assert!(fire_arm(&mut host));
        assert!(host.player.as_ref().unwrap().ate_artisan_bread);
        recv_s2c(&raw, |m| {
            matches!(m, crate::net::S2c::PlayerInfo(pi) if pi.flags3.get(6))
        });
    }

    /// C0351 / `Player.cs:45850-45853`: a client's Peddler's Satchel sends
    /// `61 SpawnBossEvent` selector -18 with its own slot; it neither flips
    /// the local world flag nor prints the line (the host handler owns those).
    #[test]
    fn a5_c0351_satchel_client_sends_minus_18() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = rig(5343, 2);
        let server = attach_client(&mut app);
        let id = app.local_id as i16;
        assert!(fire_arm(&mut app));
        recv_c2s(&server, |m| {
            matches!(m, crate::net::C2s::SpawnBossEvent(e) if e.player == id && e.event == -18)
        });
        assert!(
            !app.world.peddlers_satchel_was_used,
            "client leaves the world flag to the host"
        );
        assert!(app.chat.messages.is_empty(), "client leaves the line to the host");
        assert_eq!(app.inventory[app.selected].count, 1, "one consumed");
    }

    /// C0352 / `Player.cs:45845-45849` + `NPC.UnlockOrExchangePet` host arms:
    /// the host's own Peddler's Satchel use sets the flag, prints the line
    /// locally, broadcasts it (`NetModule{TEXT}`) and re-pushes `7 WorldInfo`.
    #[test]
    fn a5_c0352_satchel_host_broadcasts_and_repushes() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = rig(5343, 2);
        let raw = attach_host(&mut app);
        assert!(fire_arm(&mut app));
        assert!(app.world.peddlers_satchel_was_used);
        assert_eq!(app.inventory[app.selected].count, 1);
        let line = app.chat.messages.first().expect("host local line");
        assert_eq!(line.text, crate::lang::text("Misc.PeddlersSatchelUsed"));
        assert_eq!(line.color, crate::chat::COLOR_WORLD);
        recv_s2c(&raw, |m| {
            matches!(m, crate::net::S2c::NetModule { module, .. }
                if *module == crate::app::netmodules::module_id::TEXT)
        });
        recv_s2c(&raw, |m| m.msg_id() == crate::net::id::WORLD_INFO);
    }

    /// C0353/C0354 / `NPC.cs:81876-81881`: a client's license use sends `61`
    /// with -12/-13/-14 and leaves the world flags, the resident pet and the
    /// chat untouched (no local unlock or exchange).
    #[test]
    fn a5_c0353_pet_license_client_sends_selector() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        for (kind, selector) in [(4829u16, -12i16), (4830, -13), (4910, -14)] {
            let mut app = rig(kind, 2);
            let server = attach_client(&mut app);
            let id = app.local_id as i16;
            assert!(fire_arm(&mut app));
            recv_c2s(&server, |m| {
                matches!(m, crate::net::C2s::SpawnBossEvent(e)
                    if e.player == id && e.event == selector)
            });
            assert!(
                !app.world.bought_cat && !app.world.bought_dog && !app.world.bought_bunny,
                "kind {kind}: client must not mutate the bought flags"
            );
            assert!(app.chat.messages.is_empty(), "kind {kind}: no local line");
            assert_eq!(app.inventory[app.selected].count, 1, "kind {kind}: one consumed");
        }
        // A bought license with a resident pet is the exchange request: the
        // client still only sends -12 and does not reroll/heal locally.
        let mut app = rig(4829, 2);
        app.world.bought_cat = true;
        let mut cat = crate::npc::Npc::new(crate::npc::NpcKind::TownCat, 32.0, 32.0, 1, 0.0);
        cat.hp = 10;
        cat.variation_index = 0;
        app.npcs.push(cat);
        let server = attach_client(&mut app);
        let id = app.local_id as i16;
        assert!(fire_arm(&mut app));
        recv_c2s(&server, |m| {
            matches!(m, crate::net::C2s::SpawnBossEvent(e) if e.player == id && e.event == -12)
        });
        assert_eq!(app.npcs[0].hp, 10, "no local heal/exchange on the client");
        assert_eq!(app.npcs[0].variation_index, 0, "no local reroll");
        assert!(app.chat.messages.is_empty());
    }

    /// C0353 / `NPC.cs:81883-81888`: a host's own first license use sets the
    /// flag, broadcasts the `Misc.License*Used` line and re-pushes `7 WorldInfo`.
    #[test]
    fn a5_c0353_pet_license_host_unlock_broadcasts_and_repushes() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = rig(4829, 2);
        let raw = attach_host(&mut app);
        assert!(fire_arm(&mut app));
        assert!(app.world.bought_cat);
        assert_eq!(app.inventory[app.selected].count, 1);
        let line = app.chat.messages.first().expect("host local line");
        assert_eq!(line.text, crate::lang::text("Misc.LicenseCatUsed"));
        assert_eq!(line.color, crate::chat::COLOR_WORLD);
        recv_s2c(&raw, |m| {
            matches!(m, crate::net::S2c::NetModule { module, .. }
                if *module == crate::app::netmodules::module_id::TEXT)
        });
        recv_s2c(&raw, |m| m.msg_id() == crate::net::id::WORLD_INFO);
    }

    /// C0354 / `NPC.cs:81889-81939`: a host's own exchange rerolls the
    /// resident, broadcasts the Success line, pushes `56 UniqueTownNpcInfo`
    /// and the PetExchange particle module; one consumed.
    #[test]
    fn a5_c0354_pet_license_host_exchange_broadcasts() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = rig(4829, 2);
        app.world.bought_cat = true;
        let mut cat = crate::npc::Npc::new(crate::npc::NpcKind::TownCat, 32.0, 32.0, 1, 0.0);
        cat.hp = 10;
        cat.variation_index = 0;
        app.npcs.push(cat);
        let mut seed = 1i32;
        while tr_core::UnifiedRandom::new(seed).next_max(6) == 0 {
            seed += 1;
        }
        *app.rngs.stream(crate::app::RngKey::UpdatePlayers) = tr_core::UnifiedRandom::new(seed);
        let raw = attach_host(&mut app);
        let held = app.inventory[app.selected];
        app.swing = ONE_TICK_SECS;
        app.item_time = 0.0;
        assert!(run_powerup_arm_with(&mut app, held, |app, npc_type| {
            crate::town_arrival_pets::exchange_resident_pet(
                &mut app.npcs,
                npc_type,
                app.rngs.stream(crate::app::RngKey::UpdatePlayers),
                Some((&mut app.gore, &app.world)),
            )
        }));
        assert_eq!(app.inventory[app.selected].count, 1, "one consumed");
        let line = app.chat.messages.first().expect("host exchange line");
        assert_eq!(line.text, crate::lang::text("Misc.PetExchangeSuccess"));
        assert_eq!(line.color, crate::chat::COLOR_WORLD);
        assert_ne!(app.npcs[0].variation_index, 0, "the reroll changed the variation");
        assert_eq!(app.npcs[0].hp, app.npcs[0].max_hp, "healed (:81929)");
        recv_s2c(&raw, |m| m.msg_id() == crate::net::id::UNIQUE_TOWN_NPC_INFO);
        recv_s2c(&raw, |m| {
            matches!(m, crate::net::S2c::NetModule { module, .. }
                if *module == crate::app::netmodules::module_id::PARTICLES)
        });
        recv_s2c(&raw, |m| {
            matches!(m, crate::net::S2c::NetModule { module, .. }
                if *module == crate::app::netmodules::module_id::TEXT)
        });
    }
}

