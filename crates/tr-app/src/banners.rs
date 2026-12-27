//! The banner kill tally + claimable counts — `BannerSystem`
//! (`BannerSystem.cs`): the per-banner kill counts (`killCount[]`), the
//! milestone every `ItemID.Sets.KillsToBanner[bannerItem]` kills
//! (`AddNPCKillBy` `:231-258` → `AddKill` `:271-278` + `AddClaimableBanner`
//! `:260-269`), the claimable-banner pool (`claimableBanners[]` /
//! `newBanner[]` / `AnyNewClaimableBanners`) and the claim request/response
//! chain (`HandleBannerClaimRequest` `:295-324` / `HandleBannerClaimResponse`
//! `:326-339`). The milestone does NOT drop the banner item at the death
//! spot — it increments the claimable count and announces the tally in
//! (250, 250, 0); the player claims the item through the BannerClaimingUI
//! (`RequestBannerClaim` `:280-284`). The placed-banner strength
//! (`ItemID.BannerEffect`'s Classic sample, DD2-aware) rides
//! `tr_core::bestiary`.
//!
//! W4-e24: the drop-rule gate chain (`NPC.NPCLoot`'s banner arms,
//! `NPC.cs:78830-78848`) — `GetWereThereAnyInteractions` (`:79823-79831`),
//! `ExcludedFromDeathTally` (`:79793-79808`), `CountKillForBannersAndDropThem`
//! (`:79810-79821`)'s `lastInteraction`/`FindClosestPlayer` plr pick and
//! `BannerID` (`:7644-7651`). The f31 index-space reconciliation (the
//! `NPCtoBanner` keying) is already landed — this lane keeps it untouched.

use std::collections::BTreeMap;

use tr_core::bestiary;

use crate::app::netmodules::ModuleBody;

/// `Item.CommonMaxStack` (`Item.cs:49966`) — the claimable-banner cap
/// (`AddNPCKillBy`'s `claimableBanners[num] < Item.CommonMaxStack` gate,
/// `BannerSystem.cs:243`). The port's `crate::item::COMMON_MAX_STACK` is the
/// same 9999; re-stated here so the tally module reads it without the item
/// module's inventory seams.
const COMMON_MAX_STACK: u16 = 9999;

/// `BannerSystem.MaxBannerTypes` (`BannerSystem.cs:124`) — the dense array
/// length the C# allocates; the port keys sparsely but the claim-list walk
/// (`BannerClaimingUI.UpdateAndGetClaimableItemsCount`) bounds at it.
pub const MAX_BANNER_TYPES: i32 = 293;

/// The `BannerSystem` state — the kill counts, the claimable counts and the
/// new-banner flags, all keyed sparsely by banner id (the C#'s dense
/// `killCount[293]` / `claimableBanners[293]` / `newBanner[293]` arrays,
/// [`MAX_BANNER_TYPES`]).
#[derive(Default)]
pub struct BannerSystem {
    kills: BTreeMap<i32, i32>,
    claimable: BTreeMap<i32, u16>,
    new_banner: BTreeMap<i32, bool>,
    /// `BannerSystem.AnyNewClaimableBanners` (`:132`).
    pub any_new_claimable: bool,
}

impl BannerSystem {
    /// `AddNPCKillBy` (`BannerSystem.cs:231-258`): count the kill, and on the
    /// `KillsToBanner` milestone add a claimable banner (capped at
    /// `Item.CommonMaxStack`) and return the announcement text. The C#
    /// builds a `NetworkText` — `Game.EnemiesDefeatedByAnnouncement`
    /// (`{0} has defeated the {1}th {2}!`) when `plr` is a valid player slot
    /// (`0 <= plr < 255`), else `Game.EnemiesDefeatedAnnouncement`
    /// (`The {0}th {1} has been defeated!`); the port resolves the same keys
    /// through `lang::text_args` with `Lang.GetNPCName(BannerToNPC(banner))`.
    /// The caller broadcasts it in the Command color (250, 250, 0).
    ///
    /// The `Main.netMode == 1` early-return (`:233-236`) is structural in the
    /// port: the death pass never runs on a client (`npcs_phase` gates
    /// `!is_client`, `app/frame/world.rs`), so a client never tallies.
    pub fn add_npc_kill_by(
        &mut self,
        npc_type: i32,
        plr: i32,
        player_name: &str,
    ) -> Option<String> {
        self.add_npc_kill_by_updates(npc_type, plr, player_name, &mut Vec::new())
    }

    /// [`add_npc_kill_by`] plus the `Main.netMode == 2` count broadcasts
    /// (`BannerSystem.cs:265-268` `AddClaimableBanner` → `WriteClaimCountUpdate`,
    /// `:274-277` `AddKill` → `WriteKillCountUpdate`). `updates` receives the
    /// `BannerMessage::KillCount` / `BannerMessage::ClaimCount` messages in
    /// C# call order (kill first, then the milestone's claim count); the host
    /// caller fans them out with [`broadcast_count_updates`]. The plain
    /// [`add_npc_kill_by`] wrapper passes a throwaway buffer.
    pub fn add_npc_kill_by_updates(
        &mut self,
        npc_type: i32,
        plr: i32,
        player_name: &str,
        updates: &mut Vec<crate::app::netmodules::BannerMessage>,
    ) -> Option<String> {
        let banner = bestiary::npc_to_banner(npc_type);
        if banner <= 0 {
            return None;
        }
        self.add_kill(banner);
        updates.push(crate::app::netmodules::BannerMessage::KillCount {
            banner: banner as i16,
            count: self.kills(banner),
        });
        let needed = bestiary::kills_to_banner_item(bestiary::banner_to_item(banner));
        let count = self.kills(banner);
        if count % needed != 0 {
            return None;
        }
        // `:243-246`: the claimable count caps at CommonMaxStack; the
        // announcement fires regardless (the C# announces even at the cap).
        if self.claimable(banner) < COMMON_MAX_STACK {
            self.add_claimable_banner(banner);
            updates.push(crate::app::netmodules::BannerMessage::ClaimCount {
                banner: banner as i16,
                count: self.claimable(banner),
            });
        }
        let net = bestiary::banner_to_npc(banner);
        // `Lang.GetNPCName(netID)` (`Lang.cs:180-191`) — the localized row;
        // an unresolved key (no resources) falls back to the English column.
        let english = crate::bestiary::ENTRIES
            .iter()
            .find(|e| e.net_id == net)
            .map(|e| e.name)
            .unwrap_or("?");
        let npc_name = crate::lang::npc_name_or(net, english);
        let text = if (0..255).contains(&plr) {
            crate::lang::text_args(
                "Game.EnemiesDefeatedByAnnouncement",
                &[player_name.to_string(), count.to_string(), npc_name],
            )
        } else {
            crate::lang::text_args(
                "Game.EnemiesDefeatedAnnouncement",
                &[count.to_string(), npc_name],
            )
        };
        Some(text)
    }

    /// `AddKill` (`BannerSystem.cs:271-278`): `killCount[banner]++`; the
    /// `netMode == 2` `WriteKillCountUpdate` broadcast is recorded by
    /// [`Self::add_npc_kill_by_updates`] and fanned out by the host caller
    /// through [`broadcast_count_updates`].
    fn add_kill(&mut self, banner: i32) {
        *self.kills.entry(banner).or_insert(0) += 1;
    }

    /// `AddClaimableBanner` (`BannerSystem.cs:260-269`):
    /// `newBanner[banner] |= claimableBanners[banner] == 0` (the FIRST
    /// claimable arms the new-banner shine), `AnyNewClaimableBanners |=
    /// newBanner[banner]`, then `claimableBanners[banner]++`; the
    /// `netMode == 2` `WriteClaimCountUpdate` is recorded by
    /// [`Self::add_npc_kill_by_updates`].
    fn add_claimable_banner(&mut self, banner: i32) {
        let first = self.claimable(banner) == 0;
        let new = self.new_banner.entry(banner).or_insert(false);
        *new |= first;
        self.any_new_claimable |= *new;
        *self.claimable.entry(banner).or_insert(0) += 1;
    }

    /// `GetKillCount` (`BannerSystem.cs:134-137`).
    pub fn kills(&self, banner: i32) -> i32 {
        self.kills.get(&banner).copied().unwrap_or(0)
    }

    /// `GetClaimableBannerCounts()[banner]` (`BannerSystem.cs:139-142`).
    pub fn claimable(&self, banner: i32) -> u16 {
        self.claimable.get(&banner).copied().unwrap_or(0)
    }

    /// `IsNewBanner` (`BannerSystem.cs:144-147`).
    pub fn is_new_banner(&self, banner: i32) -> bool {
        self.new_banner.get(&banner).copied().unwrap_or(false)
    }

    /// `SetNewBanner` (`BannerSystem.cs:149-153`).
    pub fn set_new_banner(&mut self, banner: i32) {
        self.new_banner.insert(banner, true);
        self.any_new_claimable = true;
    }

    /// `ClearNewBanner` (`BannerSystem.cs:155-162`): clear the flag, then
    /// refresh `AnyNewClaimableBanners` if it was set.
    pub fn clear_new_banner(&mut self, banner: i32) {
        self.new_banner.insert(banner, false);
        if self.any_new_claimable {
            self.refresh_any_new_claimable();
        }
    }

    /// `RefreshAnyNewClaimableBanners` (`BannerSystem.cs:286-293`): re-OR
    /// every `newBanner` entry into the aggregate flag.
    fn refresh_any_new_claimable(&mut self) {
        self.any_new_claimable = self.new_banner.values().any(|&b| b);
    }

    /// `Clear` (`BannerSystem.cs:164-170`): zero all three arrays + the flag.
    pub fn clear(&mut self) {
        self.kills.clear();
        self.claimable.clear();
        self.new_banner.clear();
        self.any_new_claimable = false;
    }

    /// `HandleBannerClaimRequest` (`BannerSystem.cs:295-324`): the server
    /// half of a claim. `amount < 1` clamps to 1; `num = min(amount,
    /// claimable[banner])` is granted (the count decrements, the new-banner
    /// flag clears at zero), the remainder is refused. Returns
    /// `(granted, refused)` — the two `WriteClaimResponse` payloads the C#
    /// sends: `granted: true` for `num` through `SendToClientOrLoopback`
    /// (`:318`) and `granted: false` for the remainder through the
    /// server-only `SendToClient` (`:322`). Only the granted payload loops
    /// back in single player (`NetManager.cs:164-174`); `SendToClient`
    /// asserts server mode and writes no local client (`:154-162`), so the
    /// refused remainder never reaches `HandleBannerClaimResponse` there.
    pub fn handle_banner_claim_request(&mut self, banner: i32, amount: u16) -> (u16, u16) {
        let mut amount = amount.max(1);
        let num = amount.min(self.claimable(banner));
        if num > 0 {
            *self.claimable.entry(banner).or_insert(0) -= num;
            amount -= num;
            if self.claimable(banner) == 0 {
                self.new_banner.insert(banner, false);
                if self.any_new_claimable {
                    self.refresh_any_new_claimable();
                }
            }
        }
        (num, amount)
    }

    /// The kill pairs in ascending banner-id order (`BannerSystem.Save`'s
    /// per-banner counts, `BannerSystem.cs:172-186`) — the world-save
    /// section's payload; the port's sparse map where the vanilla writes a
    /// dense array.
    pub fn pairs(&self) -> impl Iterator<Item = (i32, i32)> + '_ {
        self.kills.iter().map(|(&banner, &kills)| (banner, kills))
    }

    /// The claimable pairs in ascending banner-id order
    /// (`BannerSystem.Save`'s `claimableBanners` half, `:180-185`).
    pub fn claimable_pairs(&self) -> impl Iterator<Item = (i32, u16)> + '_ {
        self.claimable
            .iter()
            .map(|(&banner, &count)| (banner, count))
    }

    /// `BannerSystem.Load` (`BannerSystem.cs:188-212`): the recorded counts
    /// replace the tally. The C# keeps only the entries its count array
    /// carries and the port's map only the recorded ones — a recorded 0
    /// stays in the map so a zeroed banner round-trips.
    pub fn load_pairs(&mut self, pairs: impl IntoIterator<Item = (i32, i32)>) {
        for (banner, kills) in pairs {
            // `BannerSystem.Load` (`BannerSystem.cs:194-197`) writes only
            // `i < killCount.Length` (293); ids outside the dense array are
            // ignored.
            if (0..MAX_BANNER_TYPES).contains(&banner) {
                self.kills.insert(banner, kills);
            }
        }
    }

    /// `BannerSystem.Load`'s `version >= 289` claimable half (`:203-211`).
    pub fn load_claimable_pairs(&mut self, pairs: impl IntoIterator<Item = (i32, u16)>) {
        for (banner, count) in pairs {
            // `:207-210`: `if (j < claimableBanners.Length)` — out-of-range
            // ids are ignored.
            if (0..MAX_BANNER_TYPES).contains(&banner) {
                self.claimable.insert(banner, count);
            }
        }
    }

    /// `BannerSystem.Load` (`BannerSystem.cs:188-212`) + the `FullState`
    /// handler's `Array.Clear(newBanner)` (`:79`). Like the C# `Load`, it
    /// overwrites only the first `min(len, 293)` dense `killCount` /
    /// `claimableBanners` entries (`if (i < killCount.Length)`) and leaves
    /// rows past the payload untouched — `Load` never clears (`Clear` does,
    /// `WorldGen.cs:6901`). The port keeps only non-zero rows (a zero clears
    /// the sparse row). R-L7-5.
    pub fn load_full_state(&mut self, kills: &[i32], claimable: &[u16]) {
        // `Array.Clear(BannerSystem.newBanner, ...)` (`BannerSystem.cs:79`).
        // The C# leaves `AnyNewClaimableBanners` untouched here; the port
        // mirrors that (the next claim/refresh recomputes it).
        self.new_banner.clear();
        for (i, &count) in kills.iter().take(MAX_BANNER_TYPES as usize).enumerate() {
            if count != 0 {
                self.kills.insert(i as i32, count);
            } else {
                self.kills.remove(&(i as i32));
            }
        }
        for (i, &count) in claimable.iter().take(MAX_BANNER_TYPES as usize).enumerate() {
            if count != 0 {
                self.claimable.insert(i as i32, count);
            } else {
                self.claimable.remove(&(i as i32));
            }
        }
    }

    /// `KillCountUpdate` (`BannerSystem.cs:86`):
    /// `killCount[banner] = reader.ReadInt32()`. The C# dense array throws
    /// on an out-of-range id; the port ignores it instead of storing a
    /// phantom row.
    pub fn set_kill_count(&mut self, banner: i32, count: i32) {
        if (0..MAX_BANNER_TYPES).contains(&banner) {
            self.kills.insert(banner, count);
        }
    }

    /// `ClaimCountUpdate` (`BannerSystem.cs:88-107`): store the count, then the
    /// two new-banner edges — clearing the shine when it hits zero and arming
    /// it on the 0→1 transition. Out-of-range ids are ignored (the C# dense
    /// arrays would throw `IndexOutOfRangeException`).
    pub fn set_claim_count(&mut self, banner: i32, count: u16) {
        if !(0..MAX_BANNER_TYPES).contains(&banner) {
            return;
        }
        let old = self.claimable(banner);
        self.claimable.insert(banner, count);
        if self.is_new_banner(banner) && count == 0 {
            self.clear_new_banner(banner);
        }
        if old == 0 && count == 1 {
            self.set_new_banner(banner);
        }
    }
}

/// `NetManager.Instance.Broadcast(NetBannersModule.WriteKillCountUpdate /
/// WriteClaimCountUpdate)` (`BannerSystem.cs:265-268`, `:274-277`): fan the
/// recorded count updates out to every client through the host server as
/// module-11 `S2c::NetModule` envelopes. The caller gates on
/// `NetRole::Host` (the C# `Main.netMode == 2`).
pub(crate) fn broadcast_count_updates(
    server: &crate::net::Server,
    updates: &[crate::app::netmodules::BannerMessage],
) {
    for msg in updates {
        server.broadcast(&crate::net::S2c::NetModule {
            module: crate::app::netmodules::module_id::BANNERS,
            body: msg.encode(),
        });
    }
}

/// `NPC.AnyInteractions` (`NPC.cs:79676-79696`): in single-player
/// (`netMode == 0`) only the local player's (`Main.myPlayer`) interaction
/// flag counts; in every other mode the C# scans all 255 slots. The port's
/// death pass runs on the host / single-player (never a client). In single
/// player only the local slot is ever written (remote strikes exist only in
/// multiplayer), so the 255-slot scan is identical there and also credits a
/// remote client's strike on a host (`app/netglue.rs` records it into
/// `player_interaction[client_slot]`).
pub fn any_interactions(player_interaction: &[bool; 256], local_slot: usize) -> bool {
    player_interaction.get(local_slot).copied().unwrap_or(false)
        || player_interaction[..255].iter().any(|&b| b)
}

/// `NPC.GetWereThereAnyInteractions` (`NPC.cs:80795-80803`): the C# reads the
/// CARRIER's `AnyInteractions` when `realLife >= 0`, else the NPC's own. A
/// linked segment resolves its carrier in `npcs` and tests the carrier's
/// `player_interaction` (`strike_pooled`, the `ApplyInteraction_Inner` port,
/// writes the interaction onto the CARRIER); a head is its own carrier in the
/// C# (`realLife = whoAmI`), so its own array is read. A no-interaction death
/// (the Golem parts' 9999 self-strike, the despawn kills) leaves the array
/// empty and the gate refuses, exactly like the C#.
pub fn get_were_there_any_interactions(
    npc: &crate::npc::Npc,
    npcs: &[crate::npc::Npc],
    local_slot: usize,
) -> bool {
    if npc.has_carrier() {
        if let Some(carrier) = carrier_of(npc, npcs) {
            return any_interactions(&carrier.player_interaction, local_slot);
        }
    }
    any_interactions(&npc.player_interaction, local_slot)
}

/// `Main.npc[realLife]` (`NPC.cs:80800`): the carrier lookup in the port's
/// stable-id terms (`Npc::carrier_index`: the WoF eye's wall, else the
/// `seg_index == 0` head of the same `worm_id`).
fn carrier_of<'a>(
    npc: &crate::npc::Npc,
    npcs: &'a [crate::npc::Npc],
) -> Option<&'a crate::npc::Npc> {
    if npc.kind == crate::npc::NpcKind::WallOfFleshEye {
        return npcs
            .iter()
            .find(|m| m.kind == crate::npc::NpcKind::WallOfFlesh && m.hp > 0);
    }
    if npc.worm_id == 0 || npc.seg_index == 0 {
        return None;
    }
    npcs.iter()
        .find(|m| m.worm_id == npc.worm_id && m.seg_index == 0)
}

/// `NPC.BannerID` (`NPC.cs:7644-7651`): the net id when `netID >= -10`,
/// else the type. The port's bestiary net ids are all `>= -10` (the slime
/// family's -1..-10), so the banner id is the net id; the `type` fallback
/// is the C#'s deeper-negative arm (no ported kind reaches it).
pub fn banner_id(net_id: i32, npc_type: i32) -> i32 {
    if net_id >= -10 {
        net_id
    } else {
        npc_type
    }
}

/// The live NPC's `NPC.BannerID()` net id — the key the banner readers need
/// (`Player.GetBannerBuffEffect` routes through
/// `BannerSystem.NPCtoBanner(npc.BannerID())`, `Player.cs:20478-20481`).
/// The kind's `cs_id` is NOT enough: every slime shares `NpcKind::Slime` and
/// `cs_id == 1` (Blue Slime), while the vanilla `netID` is the variant's
/// -1..-10 (`NPCID.cs:10659-10671`), one banner each (`NPCtoBanner`). Every
/// other kind's `cs_id` IS its vanilla `NPCID`, so `BannerID`'s `netID >=
/// -10` arm reads that. (The bestiary net id is not used here: it folds
/// worm segments onto their head's credit, a different id than the segment's
/// own `netID`, which has no banner.)
pub fn npc_banner_net_id(npc: &crate::npc::Npc) -> i32 {
    if matches!(npc.kind, crate::npc::NpcKind::Slime) {
        npc.slime.net_id()
    } else {
        npc.kind.cs_id() as i32
    }
}

/// `NPC.ExcludedFromDeathTally` (`NPC.cs:79793-79808`): the negative-net-id
/// arms (`-5` and `-1` excluded), the `NPCID.Sets.ProjectileNPC` set
/// (`NPCID.cs:10448`: 25, 30, 665, 33, 112, 666, 261, 265, 371, 516, 519)
/// and `NPCID.Sets.PositiveNPCTypesExcludedFromDeathTally`
/// (`NPCID.cs:10480`: 121, 384, 478, 479, 410, 472, 378). An excluded NPC
/// never counts toward a banner.
pub fn excluded_from_death_tally(net_id: i32) -> bool {
    if net_id < 0 {
        // `:79795-79802`: netID != -5 → return netID == -1; netID == -5 → true.
        return net_id == -5 || net_id == -1;
    }
    if projectile_npc(net_id) {
        return true;
    }
    positive_excluded_from_death_tally(net_id)
}

/// `NPCID.Sets.ProjectileNPC` (`NPCID.cs:10448`).
fn projectile_npc(net_id: i32) -> bool {
    matches!(net_id, 25 | 30 | 665 | 33 | 112 | 666 | 261 | 265 | 371 | 516 | 519)
}

/// `NPCID.Sets.PositiveNPCTypesExcludedFromDeathTally` (`NPCID.cs:10480`).
fn positive_excluded_from_death_tally(net_id: i32) -> bool {
    matches!(net_id, 121 | 384 | 478 | 479 | 410 | 472 | 378)
}

/// `NPC.IsNPCValidForBestiaryKillCredit` (`NPC.cs:78901-78914`): the
/// Slimer (121) never credits; the EoW segments (13/14/15) credit only
/// their boss head (`this.boss`); every other kind credits. The port reads
/// the live `NPC.boss` field — the EoW head's boss wire is the port's
/// (incomplete) boss table (`npc.rs`'s `boss` field doc), so a directly
/// constructed EoW head with `boss == false` does not credit until that
/// table lands (ANALYSIS "the banner drop-rule chain").
pub fn is_npc_valid_for_bestiary_kill_credit(npc_type: i32, boss: bool) -> bool {
    match npc_type {
        121 => false,
        13 | 14 | 15 => boss,
        _ => true,
    }
}

/// One `Main.player[i]` slot as `FindClosestPlayer` sees it — the
/// `active`/`dead`/`ghost` gates and the centre (`NPC.cs:77456-77492`).
#[derive(Clone, Copy, Debug)]
pub struct ClosestPlayerCandidate {
    pub active: bool,
    pub dead: bool,
    pub ghost: bool,
    pub cx: f32,
    pub cy: f32,
}

/// `NPC.FindClosestPlayer(out float)` (`NPC.cs:77456-77492`): the nearest
/// `active && !dead && !ghost` player by squared centre distance; if none
/// qualifies, the nearest `active` player (the dead/ghost fallback). `-1`
/// when no player is active. The port's single session player rides slot 0.
pub fn find_closest_player(center: (f32, f32), players: &[ClosestPlayerCandidate]) -> i32 {
    let mut best = f32::MAX;
    let mut pick = -1i32;
    for (i, p) in players.iter().enumerate() {
        if p.active && !p.dead && !p.ghost {
            let d = dist_sq(center, (p.cx, p.cy));
            if d < best {
                best = d;
                pick = i as i32;
            }
        }
    }
    if pick < 0 {
        for (i, p) in players.iter().enumerate() {
            if p.active {
                let d = dist_sq(center, (p.cx, p.cy));
                if d < best {
                    best = d;
                    pick = i as i32;
                }
            }
        }
    }
    pick
}

/// `Vector2.DistanceSquared` — the squared centre distance (the C# compares
/// squared distances, taking the sqrt only for the out param).
fn dist_sq(a: (f32, f32), b: (f32, f32)) -> f32 {
    let dx = a.0 - b.0;
    let dy = a.1 - b.1;
    dx * dx + dy * dy
}

/// `FakeCursorItem` (`GameContent/FakeCursorItem.cs`): the pending-claim
/// cursor overlay the BannerClaimingUI shows while a claim is in flight.
/// `Add` (`:42-56`) sets/stacks the type; `Remove` (`:63-72`) decrements and
/// clears at zero. The `Item` getter adds `Main.mouseItem.stack` when the
/// cursor is non-air — the port's claim delivery reads the mouse item
/// separately, so this struct carries the fake half only.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct FakeCursorItem {
    item_type: i32,
    stack: i32,
    prefix: i32,
}

impl FakeCursorItem {
    /// `FakeCursorItem.Add(itemType, itemStack, itemPrefix)` (`:42-56`):
    /// a zero stack is a no-op; the same type stacks, a different type
    /// replaces.
    pub fn add(&mut self, item_type: i32, item_stack: i32, item_prefix: i32) {
        if item_stack == 0 {
            return;
        }
        if self.item_type == item_type {
            self.stack += item_stack;
        } else {
            self.stack = item_stack;
        }
        self.item_type = item_type;
        self.prefix = item_prefix;
    }

    /// `FakeCursorItem.Remove(itemType, itemStack)` (`:63-72`): only the
    /// matching type decrements; `stack <= 0` clears the type.
    pub fn remove(&mut self, item_type: i32, item_stack: i32) {
        if item_stack != 0 && self.item_type == item_type {
            self.stack -= item_stack;
            if self.stack <= 0 {
                self.item_type = 0;
            }
        }
    }

    /// `FakeCursorItem.Reset` (`:36-40`).
    pub fn reset(&mut self) {
        self.item_type = 0;
        self.stack = 0;
    }

    pub fn item_type(&self) -> i32 {
        self.item_type
    }

    pub fn stack(&self) -> i32 {
        self.stack
    }

    pub fn prefix(&self) -> i32 {
        self.prefix
    }
}

/// `Player.GetBannerBuffEffect` (`Player.cs:20483-20493`) + the
/// `BannerEffect` Classic sample: `Some((dealt, received))` when the NPC's
/// banner stands in the scene window, `None` otherwise. The ten DD2 banners
/// carry `BannerEffect.Reduced` (0.2) — `1.1/0.9167` — while every other
/// banner the default `BannerEffect(1f)` (`1.5/0.75`)
/// (`ItemID.cs:23-31,1301-1302`; [`bestiary::banner_effect_classic`]).
/// `npc_banner_buff` lives in the `NPCtoBanner` index space — the C# scan
/// writes `NPCBannerBuff[num3]` with the -21-shifted decode
/// (`SceneMetrics.cs:424-440`, the port's `banner_num_from_frame`), the
/// same space this reader's `npc_to_banner` lookup reads.
pub fn banner_buff_for(
    metrics: &tr_core::scene::SceneMetrics,
    net_id: i32,
) -> Option<(f32, f32)> {
    let banner = bestiary::npc_to_banner(net_id);
    if banner <= 0 {
        return None;
    }
    metrics
        .npc_banner_buff
        .get(banner as usize)
        .copied()
        .filter(|b| *b)
        .map(|_| bestiary::banner_effect_classic(banner))
}

/// `BannerSystem.RequestBannerClaim` (`BannerSystem.cs:280-284`): the claim
/// half — `FakeCursorItem.Add(BannerToItem(banner), amount)` arms the
/// pending-claim cursor overlay, then
/// `NetManager.Instance.SendToServerOrLoopback(WriteClaimRequest(...))`
/// (`:283`) routes the request by `Main.netMode` (`NetManager.cs:115-129`):
/// a remote client (`netMode == 1`) sends the module-11 `ClaimRequest` to the
/// host and waits for the reply (applied by [`handle_banner_claim_response`]);
/// in single player (`netMode == 0`) and in Host & Play (the UI process is the
/// host's own loopback client, `netMode == 1`, while `NetRole::Host` is the
/// server it talks to, A09-0168) the server half runs inline (see
/// [`claim_banner`]). The `SoundEngine.PlaySound(7)` grab cue rides the caller
/// (`BannerClaimingUI.SendRequestForBanner`, `BannerClaimingUI.cs`).
pub fn request_banner_claim(app: &mut crate::app::App, banner: i32, amount: u16) {
    let item = bestiary::banner_to_item(banner);
    app.fake_cursor.add(item, amount as i32, 0);
    // `SendToServerOrLoopback` netMode == 1: `SendToServer(packet)`
    // (`NetManager.cs:117-120`) — a client packetizes the claim (the C#
    // `NetBannersModule.WriteClaimRequest`, `:50-57`); the host arm
    // (`netmodules.rs`) runs `HandleBannerClaimRequest` and answers with
    // `ClaimResponse`, which [`handle_banner_claim_response`] applies.
    if let crate::app::NetRole::Client(_) = &app.net {
        app.send_module(
            crate::app::netmodules::module_id::BANNERS,
            &crate::app::netmodules::BannerMessage::ClaimRequest {
                banner: banner as i16,
                amount,
            }
            .encode(),
        );
        return;
    }
    // A09-0168 — Host & Play (`NetRole::Host`): the UI process is the host's
    // own loopback client (`netMode == 1`), so `SendToServerOrLoopback`
    // reaches the local server (`BannerSystem.cs:295-324`):
    // `HandleBannerClaimRequest` grants what it can, broadcasts
    // `ClaimCountUpdate` (`:306-309`) and answers the requester with
    // `ClaimResponse` (`:318`, `:322`). Run the server half inline
    // (`claim_banner` applies the granted reply), then clear the refused
    // remainder from the cursor too: the host's own client is a connected
    // client, so the server's `SendToClient` (`NetManager.cs:154-162`) does
    // reach it (unlike single player).
    if matches!(&app.net, crate::app::NetRole::Host(_)) {
        let granted = claim_banner(app, banner, amount);
        let refused = amount.max(1).saturating_sub(granted);
        if refused > 0 {
            // `HandleBannerClaimResponse(banner, amount, granted: false)`
            // (`BannerSystem.cs:326-329`): `FakeCursorItem.Remove`.
            app.fake_cursor.remove(item, refused as i32);
        }
        return;
    }
    // `SendToServerOrLoopback` netMode == 0: `SendToSelf(packet)`
    // (`NetManager.cs:121-124`) — the server half runs, then only the
    // GRANTED response loops back (the C# `SendToClientOrLoopback`,
    // `BannerSystem.cs:283,318`). The refused remainder leaves through the
    // server-only `SendToClient` (`:322`), which has no local client to
    // write to in single player — the fake cursor keeps those units.
    claim_banner(app, banner, amount);
}

/// The single-player claim loopback — `HandleBannerClaimRequest`
/// (`BannerSystem.cs:295-324`, the server half) followed by the GRANTED
/// `HandleBannerClaimResponse` (`:326-339`, the client half). In single player
/// only the granted payload is sent with `SendToClientOrLoopback` (`:318`);
/// the refused remainder goes through `SendToClient` (`:322`), which has no
/// connected client to write to (`NetManager.cs:154-162`), so the C# never
/// processes the refused response here and those units stay in
/// `FakeCursorItem` (the rare over-request state; `BannerClaimingUI` passes
/// the claimable stack, so `refused == 0` on the normal path). The granted
/// units fill the mouse item first (`Main.mouseItem.TryAddStack`, only while
/// the inventory is open and the player is alive), then `QuickSpawnItem`'s
/// `GetItem` walk fills the pack, and only the leftover drops at the player
/// centre (`Player.QuickSpawnItem(GetItemSource_InventoryOverflow(), ...)`).
/// Returns the granted count (the caller's sound/UX hook).
///
/// RNG: the claim runs from the draw pass (`BannerClaimingUI.DrawBannersList`
/// under `DrawInventory`, `Main.cs:42813`), outside every `SwapRandom`, so
/// every draw (pickup pitch, scatter, prefix) reads the bare `Main.rand`
/// stream (`app.rngs.global()`).
pub fn claim_banner(app: &mut crate::app::App, banner: i32, amount: u16) -> u16 {
    let (granted, _refused) = app.banners.handle_banner_claim_request(banner, amount);
    let item = bestiary::banner_to_item(banner);
    // `HandleBannerClaimRequest`'s host broadcast (`BannerSystem.cs:306-309`):
    // the decremented claimable count fans out when `Main.netMode == 2` — the
    // server-half call on a Host app (a remote client's request is broadcast
    // by the module-11 host arm in `app/netmodules.rs`; the host player's own
    // claim request runs the same half inline from `request_banner_claim`,
    // A09-0168).
    if granted > 0 {
        let count = app.banners.claimable(banner);
        if let crate::app::NetRole::Host(server) = &app.net {
            server.broadcast(&crate::net::S2c::NetModule {
                module: crate::app::netmodules::module_id::BANNERS,
                body: crate::app::netmodules::BannerMessage::ClaimCount {
                    banner: banner as i16,
                    count,
                }
                .encode(),
            });
        }
    }
    // `HandleBannerClaimResponse(banner, granted, true)`: remove the granted
    // units from the fake cursor, then deliver them.
    if granted > 0 {
        app.fake_cursor.remove(item, granted as i32);
        deliver_claimed_banner(app, item as u16, granted);
    }
    // `BannerSystem.cs:320-323`: the refused remainder is sent with the
    // server-only `SendToClient`, which does NOT loop back in single player
    // (`NetManager.cs:154-174`) — `HandleBannerClaimResponse(banner, refused,
    // false)` never runs here, so the fake cursor keeps those units exactly
    // like vanilla SP. (A multiplayer client receives the packet and clears
    // them in [`handle_banner_claim_response`].)
    granted
}

/// `HandleBannerClaimResponse` (`BannerSystem.cs:326-339`) — the client half of
/// a REMOTE claim (the server already consumed the count and sent the
/// response): remove the granted/refused units from the fake-cursor overlay,
/// then deliver the granted ones exactly like the single-player loopback. Used
/// by the module-11 client arm (R-L7-5).
pub fn handle_banner_claim_response(
    app: &mut crate::app::App,
    banner: i32,
    amount: u16,
    granted: bool,
) {
    let item = bestiary::banner_to_item(banner);
    // `FakeCursorItem.Remove(num, amount)` (`:329`).
    app.fake_cursor.remove(item, amount as i32);
    if granted {
        deliver_claimed_banner(app, item as u16, amount);
    }
}

/// `HandleBannerClaimResponse`'s granted delivery (`BannerSystem.cs:330-338`):
/// `(!Main.playerInventory || localPlayer.dead || !mouseItem.TryAddStack(...))
/// && amountLeftToAdd > 0` → `QuickSpawnItem(GetItemSource_InventoryOverflow(),
/// num, amountLeftToAdd)`. The port fills the mouse item only while the
/// inventory is open and the player is alive; the remainder then rides
/// `QuickSpawnItem` → `GetOrDropItem` → `GetItem` (`Player.cs:7157-7186`,
/// `:39719-39789`) — occupied stacks merge (0..50), the `useStyle != 0`
/// empty hotbar arm (0..10), then the empty reverse scan (49..0) — and ONLY
/// the leftover `Item` goes to `Item.RequestNewItem` at the player centre.
fn deliver_claimed_banner(app: &mut crate::app::App, item: u16, amount: u16) {
    let mut left = amount as u32;
    let cursor_can_take = app.inventory_open
        && app.player.as_ref().is_some_and(|p| !p.dead);
    // `BannerSystem.cs:334`: `(!Main.playerInventory || localPlayer.dead ||
    // !Main.mouseItem.TryAddStack(num, ref amountLeftToAdd)) &&
    // amountLeftToAdd > 0`. `TryAddStack` returns true even on a partial
    // stack (`Item.cs:41760-41762`), so the C# short-circuits the
    // QuickSpawnItem arm and drops the remainder in that case.
    let took = cursor_can_take && app.mouse_item.try_add_stack(item, &mut left);
    if !took && left > 0 {
        // `QuickSpawnItem(GetItemSource_InventoryOverflow(), num, amountLeftToAdd)`
        // (`BannerSystem.cs:336` → `Player.cs:7157-7178`): the int overload
        // makes the item (`SetDefaults`, `Prefix(-1)`, `stack = left`), then
        // `GetOrDropItem(item, PickupItemFromWorld)` runs `GetItem`
        // (`Player.cs:39719-39789`): the inventory fills (ammo/occupied/hotbar/
        // empty reverse) with `PlaySound(7/38)` + `PopupText(RegularItemPickup)`
        // + `NotifyItemPickup` per accepted slot (`:39879-39956`), the enabled
        // void vault is the LAST resort (`:39784-39787`), and only the leftover
        // `Item` goes to `RequestNewItem(..., Center, ..., ReserveForLocalPlayer)`
        // (`Player.cs:7185`). The claim click runs in the draw pass
        // (`BannerClaimingUI.DrawBannersList`, `Main.cs:42813`), outside every
        // `SwapRandom`, so all draws read the bare `Main.rand` (`rngs.global()`).
        let show_item_text = app.settings.pickup_text;
        let bottom_world = app.world.height as f32 * tr_core::TILE_PX;
        let (cx, cy, vault_enabled) = app.player.as_ref().map_or((0.0, 0.0, false), |p| {
            let (cx, cy) = p.center();
            (cx, cy, p.void_vault_enabled)
        });
        let favorite_slots = app.favorite_slots.clone();
        let rng = app.rngs.global();
        // `QuickSpawnItem(int)`'s `item2.Prefix(-1)` (`Player.cs:7162`) runs
        // BEFORE `GetItem`'s fills (so its draws precede the pitch draws).
        let prefix = crate::prefix::roll_prefix(item, -1, rng);
        let audio = &mut app.audio;
        let mut remaining = crate::item::deposit_pickup(
            &mut app.inventory,
            &mut app.equip.ammo,
            item,
            prefix,
            left,
            |i| favorite_slots.contains(&i),
            &mut |_idx, moved, _was_empty| {
                if moved == 0 {
                    return;
                }
                // `Player.cs:39881`/`:39949`: `PlaySound(IsACoin ? 38 : 7)`
                // before each fill; the case-7 pitch draw rides the global
                // stream (`LegacySoundPlayer.cs:717-726`).
                audio.play_pickup_sound(crate::registry::is_coin(item), rng);
                // `:39889`/`:39955`: `PopupText.NewText(RegularItemPickup, ...)`.
                crate::world_sim::items::spawn_pickup_popup(
                    &mut app.popup_texts,
                    &app.lookups,
                    show_item_text,
                    bottom_world,
                    crate::popup_text::Context::RegularItemPickup,
                    item,
                    prefix,
                    moved,
                    [cx, cy],
                );
                // `AchievementsHelper.NotifyItemPickup` (`:39505`/`:39571`).
                if app
                    .achievements
                    .notify(crate::achievements::CondKind::ItemPickup(item))
                    .is_some()
                {
                    log::info!("achievement completed");
                }
            },
        );
        // `Player.cs:39784-39787`: `settings.CanGoIntoVoidVault &&
        // IsVoidVaultEnabled && CanVoidVaultAccept(newItem) &&
        // GetItem_VoidVault(...)` returns air, so no world drop spawns.
        if remaining > 0 && vault_enabled && crate::bank::can_void_vault_accept(item) {
            if let Some(p) = app.player.as_mut() {
                let mut carry =
                    crate::item::carry_slots_mut(&mut app.inventory, &mut app.equip.coins, None);
                let taken = crate::bank::void_vault_take(
                    &mut p.banks[3],
                    item,
                    prefix,
                    remaining,
                    crate::registry::max_stack(item),
                    crate::registry::is_coin(item),
                    Some(&mut carry),
                    audio,
                    rng,
                    Some(&mut app.favorite_slots),
                );
                // The vault fills' `ItemPickupToVoidContainer` popup (the fills
                // merge in the pool to one popup whose stack is the total moved).
                crate::world_sim::items::spawn_pickup_popup(
                    &mut app.popup_texts,
                    &app.lookups,
                    show_item_text,
                    bottom_world,
                    crate::popup_text::Context::ItemPickupToVoidContainer,
                    item,
                    prefix,
                    taken,
                    [cx, cy],
                );
                remaining -= taken;
            }
        }
        // `GetOrDropItem` (`Player.cs:7181-7186`): `RequestNewItem(..., Center,
        // item2.type, item2.stack, item2.prefix, ReserveForLocalPlayer)` — the
        // centred 16×16 box (`center - SIZE/2`, no tile +1 bias), the two scatter
        // draws on the global stream and `enemyGrabDelayTime = 100`.
        if remaining > 0 {
            crate::world_sim::items::spawn_inventory_overflow_drop(
                &mut app.items,
                rng,
                item,
                remaining,
                glam::Vec2::new(cx, cy),
                prefix,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The announcement keys resolve through the shipped en-US resources;
    /// the tests hold the lang lock for the whole read (the `lang::test_lock`
    /// convention — a parallel culture switch would race the singleton).
    fn lang_guard() -> std::sync::MutexGuard<'static, ()> {
        let g = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        g
    }

    #[test]
    fn the_milestone_lands_every_kills_to_banner() {
        // The announcement reads the live language manager — pin the culture
        // like the other lang-reading tests (the shared `test_lock`).
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        // The blue slime needs 50 kills for the banner milestone; the 50th
        // returns the announcement, the 49th returns nothing.
        let mut sys = BannerSystem::default();
        let mut last = None;
        for _ in 0..49 {
            last = sys.add_npc_kill_by(1, 0, "Belsin");
        }
        assert_eq!(last, None);
        last = sys.add_npc_kill_by(1, 0, "Belsin");
        let text = last.take().expect("the 50th kill lands the milestone");
        // `Game.EnemiesDefeatedByAnnouncement` = "{0} has defeated the {1}th {2}!"
        assert_eq!(text, "Belsin has defeated the 50th Blue Slime!", "{text}");
        assert_eq!(sys.kills(69), 50);
        // The milestone made the banner CLAIMABLE, not a world drop.
        assert_eq!(sys.claimable(69), 1);
        assert!(sys.is_new_banner(69));
        assert!(sys.any_new_claimable);
        // The Pinky needs only 25 (`ItemID.cs:1304`'s override).
        let mut sys = BannerSystem::default();
        for _ in 0..25 {
            last = sys.add_npc_kill_by(-4, 0, "Belsin");
        }
        assert!(last.is_some());
        assert_eq!(sys.claimable(151), 1);
    }

    #[test]
    fn the_invalid_plr_announces_the_unnamed_form() {
        let _g = lang_guard();
        // plr 255 (the unset lastInteraction sentinel) → the plain
        // `Game.EnemiesDefeatedAnnouncement` = "The {0}th {1} has been defeated!"
        let mut sys = BannerSystem::default();
        let mut last = None;
        for _ in 0..50 {
            last = sys.add_npc_kill_by(1, 255, "Belsin");
        }
        assert_eq!(
            last.unwrap(),
            "The 50th Blue Slime has been defeated!"
        );
    }

    #[test]
    fn the_claimable_count_caps_at_common_max_stack() {
        let _g = lang_guard();
        // 50 kills per milestone; CommonMaxStack (9999) milestones saturate
        // the claimable count, but the tally keeps counting + announcing.
        let mut sys = BannerSystem::default();
        for _ in 0..(50 * (COMMON_MAX_STACK as i32 + 2)) {
            sys.add_npc_kill_by(1, 0, "Belsin");
        }
        assert_eq!(sys.claimable(69), COMMON_MAX_STACK, "the cap holds");
        assert_eq!(sys.kills(69), 50 * (COMMON_MAX_STACK as i32 + 2));
    }

    #[test]
    fn the_claim_request_grants_up_to_the_claimable_count() {
        // `HandleBannerClaimRequest`: amount clamps to >= 1, grants
        // min(amount, claimable), refuses the remainder.
        let mut sys = BannerSystem::default();
        sys.load_claimable_pairs([(69, 3)]);
        sys.set_new_banner(69);
        // Request 5 of 3: grant 3, refuse 2; the count zeroes + the flag clears.
        assert_eq!(sys.handle_banner_claim_request(69, 5), (3, 2));
        assert_eq!(sys.claimable(69), 0);
        assert!(!sys.is_new_banner(69));
        assert!(!sys.any_new_claimable);
        // A zero amount clamps to 1; an empty pool grants nothing.
        assert_eq!(sys.handle_banner_claim_request(69, 0), (0, 1));
        // A partial claim keeps the remainder + the flag.
        sys.load_claimable_pairs([(69, 4)]);
        sys.set_new_banner(69);
        assert_eq!(sys.handle_banner_claim_request(69, 2), (2, 0));
        assert_eq!(sys.claimable(69), 2);
        assert!(sys.is_new_banner(69), "a non-zero pool keeps the shine");
    }

    #[test]
    fn the_new_banner_flag_tracks_the_first_claimable() {
        let _g = lang_guard();
        let mut sys = BannerSystem::default();
        // The first milestone arms the shine; the second does not re-arm it
        // (the `|= claimable == 0` gate is false once the count is positive).
        for _ in 0..50 {
            sys.add_npc_kill_by(1, 0, "Belsin");
        }
        assert!(sys.is_new_banner(69));
        sys.clear_new_banner(69);
        assert!(!sys.is_new_banner(69));
        assert!(!sys.any_new_claimable);
        for _ in 0..50 {
            sys.add_npc_kill_by(1, 0, "Belsin");
        }
        // claimable was 1 (non-zero) at the second milestone → no re-shine.
        assert!(!sys.is_new_banner(69));
        assert_eq!(sys.claimable(69), 2);
    }

    #[test]
    fn the_death_tally_exclusions_match_the_csharp_sets() {
        // `ExcludedFromDeathTally` (NPC.cs:79793-79808).
        assert!(excluded_from_death_tally(-1), "the -1 arm");
        assert!(excluded_from_death_tally(-5), "the -5 arm");
        assert!(!excluded_from_death_tally(-3), "the green slime counts");
        assert!(!excluded_from_death_tally(-4), "the pinky counts");
        // ProjectileNPC set (NPCID.cs:10448).
        for id in [25, 30, 665, 33, 112, 666, 261, 265, 371, 516, 519] {
            assert!(excluded_from_death_tally(id), "projectile npc {id}");
        }
        // PositiveNPCTypesExcludedFromDeathTally (NPCID.cs:10480).
        for id in [121, 384, 478, 479, 410, 472, 378] {
            assert!(excluded_from_death_tally(id), "excluded positive {id}");
        }
        // A plain banner-carrying kind is not excluded.
        assert!(!excluded_from_death_tally(1), "the blue slime counts");
        assert!(!excluded_from_death_tally(3), "the zombie counts");
    }

    #[test]
    fn the_bestiary_credit_gate_matches_the_csharp() {
        // `IsNPCValidForBestiaryKillCredit` (NPC.cs:78901-78914).
        assert!(!is_npc_valid_for_bestiary_kill_credit(121, true));
        assert!(is_npc_valid_for_bestiary_kill_credit(13, true));
        assert!(!is_npc_valid_for_bestiary_kill_credit(13, false));
        assert!(!is_npc_valid_for_bestiary_kill_credit(14, false));
        assert!(!is_npc_valid_for_bestiary_kill_credit(15, false));
        assert!(is_npc_valid_for_bestiary_kill_credit(1, false));
    }

    #[test]
    fn the_banner_id_keeps_the_net_id_above_minus_ten() {
        // `BannerID` (NPC.cs:7644-7651).
        assert_eq!(banner_id(1, 1), 1);
        assert_eq!(banner_id(-4, 1), -4);
        assert_eq!(banner_id(-10, 1), -10);
        // Below -10 the type stands in (no ported kind reaches it).
        assert_eq!(banner_id(-11, 81), 81);
    }

    #[test]
    fn find_closest_player_prefers_the_living_then_falls_back() {
        let c = |active, dead, ghost, cx, cy| ClosestPlayerCandidate {
            active,
            dead,
            ghost,
            cx,
            cy,
        };
        // The living player wins over a nearer dead one.
        let players = [c(true, true, false, 0.0, 0.0), c(true, false, false, 100.0, 0.0)];
        assert_eq!(find_closest_player((0.0, 0.0), &players), 1);
        // No living player: the nearest active (dead) one is the fallback.
        let players = [c(true, true, false, 50.0, 0.0), c(true, true, false, 10.0, 0.0)];
        assert_eq!(find_closest_player((0.0, 0.0), &players), 1);
        // No active player at all: -1.
        let players = [c(false, false, false, 0.0, 0.0)];
        assert_eq!(find_closest_player((0.0, 0.0), &players), -1);
        // The ghost is skipped in the living pass.
        let players = [c(true, false, true, 0.0, 0.0), c(true, false, false, 5.0, 0.0)];
        assert_eq!(find_closest_player((0.0, 0.0), &players), 1);
    }

    #[test]
    fn fake_cursor_item_stacks_and_removes() {
        let mut f = FakeCursorItem::default();
        f.add(1683, 2, 0);
        assert_eq!((f.item_type(), f.stack()), (1683, 2));
        f.add(1683, 3, 0);
        assert_eq!(f.stack(), 5, "the same type stacks");
        f.add(1684, 1, 0);
        assert_eq!((f.item_type(), f.stack()), (1684, 1), "a new type replaces");
        f.remove(1684, 1);
        assert_eq!(f.item_type(), 0, "the zero stack clears the type");
        f.remove(9999, 5);
        assert_eq!(f.item_type(), 0, "a mismatched type is a no-op");
    }

    #[test]
    fn the_strength_needs_the_placed_banner() {
        let mut metrics = tr_core::scene::SceneMetrics::new();
        assert_eq!(banner_buff_for(&metrics, 1), None);
        metrics.npc_banner_buff[69] = true;
        assert_eq!(banner_buff_for(&metrics, 1), Some((1.5, 0.75)));
        // A net id without a banner never buffs.
        assert_eq!(banner_buff_for(&metrics, 50), None);
    }

    #[test]
    fn clear_zeroes_the_tally_and_the_pool() {
        let _g = lang_guard();
        let mut sys = BannerSystem::default();
        for _ in 0..50 {
            sys.add_npc_kill_by(1, 0, "Belsin");
        }
        assert_eq!(sys.kills(69), 50);
        assert_eq!(sys.claimable(69), 1);
        assert!(sys.any_new_claimable);
        // `BannerSystem.Clear` (BannerSystem.cs:164-170): all three arrays
        // zero, the aggregate flag down.
        sys.clear();
        assert_eq!(sys.kills(69), 0);
        assert_eq!(sys.claimable(69), 0);
        assert!(!sys.is_new_banner(69));
        assert!(!sys.any_new_claimable);
        assert_eq!(sys.pairs().count(), 0);
        assert_eq!(sys.claimable_pairs().count(), 0);
    }

    #[test]
    fn the_claimable_pairs_round_trip_the_load() {
        // `BannerSystem.Load`'s claimable half restores the pool; the pairs
        // walk ascending banner id (the save's deterministic order).
        let mut sys = BannerSystem::default();
        sys.load_claimable_pairs([(151, 2), (69, 1)]);
        let pairs: Vec<(i32, u16)> = sys.claimable_pairs().collect();
        assert_eq!(pairs, vec![(69, 1), (151, 2)]);
        assert_eq!(sys.claimable(69), 1);
        assert_eq!(sys.claimable(151), 2);
        // The load does NOT arm the new-banner shine (the C# Load only fills
        // claimableBanners; newBanner stays cleared on a world load).
        assert!(!sys.is_new_banner(69));
        assert!(!sys.any_new_claimable);
    }

    #[test]
    fn the_max_banner_types_matches_the_csharp_array() {
        // `BannerSystem.MaxBannerTypes` (BannerSystem.cs:124) — the dense
        // array length the claim-list walk bounds at.
        assert_eq!(MAX_BANNER_TYPES, 293);
    }

    /// W4-e24 — the single-player claim loopback end to end: a milestone
    /// makes the banner claimable, `request_banner_claim` arms the fake
    /// cursor and delivers the granted units to the mouse item (the
    /// inventory is open, the player alive), the pool decrements and the
    /// fake cursor clears. The closed-inventory path rides `QuickSpawnItem`
    /// → `GetItem`: the banner fills the hotbar first, and only a full
    /// inventory drops it at the player centre.
    #[test]
    fn w4_e24_the_claim_loopback_delivers_to_the_cursor() {
        let _g = lang_guard();
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world = crate::test_world_helpers::ground();
        let mut player = crate::player::Player::spawn(&app.world);
        player.x = 100.0 * tr_core::TILE_PX;
        player.y = 110.0 * tr_core::TILE_PX;
        app.player = Some(player);
        app.inventory_open = true;
        // 50 Blue Slime kills → the Slime Banner (69) claimable.
        for _ in 0..50 {
            app.banners.add_npc_kill_by(1, 0, "Belsin");
        }
        assert_eq!(app.banners.claimable(69), 1);
        // The claim: the fake cursor arms then clears, the banner lands on
        // the mouse item (1683 = BannerToItem(69)).
        request_banner_claim(&mut app, 69, 1);
        assert_eq!(app.banners.claimable(69), 0);
        assert_eq!(app.fake_cursor.item_type(), 0, "the loopback clears the overlay");
        assert_eq!((app.mouse_item.kind, app.mouse_item.count), (1683, 1));
        assert!(app.items.is_empty(), "no overflow drop — the cursor took it");
    }

    /// A09-0168 — Host & Play host's own claim request reaches the local
    /// server (`BannerSystem.cs:280-284`, `:295-324`): `HandleBannerClaimRequest`
    /// runs, broadcasts `ClaimCountUpdate` (`:306-309`) to connected clients,
    /// the granted `ClaimResponse` (`:318`) fills the mouse item and the
    /// refused remainder clears the fake-cursor overlay (the host's own
    /// loopback client receives the server's `SendToClient`, `:322` /
    /// `NetManager.cs:154-162`).
    #[test]
    fn a09_0168_host_claim_request_runs_the_server_half_and_broadcasts() {
        fn read_frames(sock: &mut std::net::TcpStream) -> Vec<crate::net::S2c> {
            use std::io::Read;
            sock.set_read_timeout(Some(std::time::Duration::from_millis(400)))
                .unwrap();
            let mut frames = Vec::new();
            loop {
                let mut hdr = [0u8; 2];
                if sock.read_exact(&mut hdr).is_err() {
                    break;
                }
                let len = u16::from_le_bytes(hdr) as usize;
                if len < 3 {
                    break;
                }
                let mut body = vec![0u8; len - 2];
                if sock.read_exact(&mut body).is_err() {
                    break;
                }
                if let Some(f) = crate::net::S2c::decode(
                    body[0],
                    &mut crate::net::NetReader::new(&body[1..]),
                ) {
                    frames.push(f);
                }
            }
            frames
        }

        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world = crate::test_world_helpers::ground();
        let mut player = crate::player::Player::spawn(&app.world);
        player.x = 100.0 * tr_core::TILE_PX;
        player.y = 110.0 * tr_core::TILE_PX;
        app.player = Some(player);
        app.inventory_open = true;
        let server = crate::net::Server::start(0, String::new()).unwrap();
        let mut peer = std::net::TcpStream::connect(server.addr()).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while server.client_count() < 1 && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(server.client_count(), 1, "the loopback peer registered");
        server.set_state(1, crate::net::slot_state::IN_WORLD);
        app.net = crate::app::NetRole::Host(server);
        app.banners.load_claimable_pairs([(69, 3)]);
        let item = bestiary::banner_to_item(69);

        // Claim 1 of 3: the server half decrements the pool, the granted reply
        // takes the banner into the mouse item, the ClaimCount reaches the peer.
        request_banner_claim(&mut app, 69, 1);
        assert_eq!(app.banners.claimable(69), 2, "HandleBannerClaimRequest ran");
        assert_eq!(
            app.fake_cursor.item_type(),
            0,
            "the granted reply clears the overlay"
        );
        assert_eq!(app.fake_cursor.stack(), 0);
        assert_eq!((app.mouse_item.kind, app.mouse_item.count), (item as u16, 1));
        assert!(app.items.is_empty(), "no overflow drop — the cursor took it");
        let frames = read_frames(&mut peer);
        let claim_counts: Vec<(i16, u16)> = frames
            .iter()
            .filter_map(|f| match f {
                crate::net::S2c::NetModule { module, body }
                    if *module == crate::app::netmodules::module_id::BANNERS =>
                {
                    match crate::app::netmodules::BannerMessage::read_from(
                        &mut crate::net::NetReader::new(body),
                    ) {
                        Some(crate::app::netmodules::BannerMessage::ClaimCount {
                            banner,
                            count,
                        }) => Some((banner, count)),
                        _ => None,
                    }
                }
                _ => None,
            })
            .collect();
        assert_eq!(
            claim_counts,
            vec![(69, 2)],
            "host broadcast ClaimCountUpdate"
        );

        // Over-request 5 of 2: grant 2 onto the mouse item, refuse 3 and clear
        // the refused remainder from the fake cursor via the refused reply.
        request_banner_claim(&mut app, 69, 5);
        assert_eq!(app.banners.claimable(69), 0);
        assert_eq!(
            app.fake_cursor.item_type(),
            0,
            "the refused reply clears the overlay"
        );
        assert_eq!(app.fake_cursor.stack(), 0);
        assert_eq!(app.mouse_item.count, 3, "1 + 2 granted banners");
        assert!(app.items.is_empty(), "no overflow drop");
    }

    /// `AddKill`/`AddClaimableBanner`'s broadcasts (`BannerSystem.cs:265-268`,
    /// `:274-277`): every kill records a `KillCount` update; the milestone
    /// records the `ClaimCount` right after it, in C# call order.
    #[test]
    fn add_npc_kill_by_updates_records_the_kill_and_claim_count_broadcasts() {
        let _g = lang_guard();
        let mut sys = BannerSystem::default();
        let mut updates = Vec::new();
        for i in 1..=49 {
            updates.clear();
            assert!(sys.add_npc_kill_by_updates(1, 0, "Belsin", &mut updates).is_none());
            assert_eq!(updates.len(), 1, "kill {i}: only the kill count");
            assert_eq!(
                updates[0],
                crate::app::netmodules::BannerMessage::KillCount {
                    banner: 69,
                    count: i,
                }
            );
        }
        updates.clear();
        assert!(sys.add_npc_kill_by_updates(1, 0, "Belsin", &mut updates).is_some());
        assert_eq!(sys.kills(69), 50);
        let last = crate::app::netmodules::BannerMessage::KillCount {
            banner: 69,
            count: 50,
        };
        let claim = crate::app::netmodules::BannerMessage::ClaimCount {
            banner: 69,
            count: 1,
        };
        // Kill first (`AddKill`), then the milestone's claim update.
        assert_eq!(updates, vec![last, claim]);
    }

    #[test]
    fn w4_e24_the_claim_overflow_fills_the_inventory_then_drops_the_rest() {
        let _g = lang_guard();
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world = crate::test_world_helpers::ground();
        let mut player = crate::player::Player::spawn(&app.world);
        player.x = 100.0 * tr_core::TILE_PX;
        player.y = 110.0 * tr_core::TILE_PX;
        app.player = Some(player);
        // The inventory is CLOSED: the cursor cannot take the grant.
        app.inventory_open = false;
        for _ in 0..50 {
            app.banners.add_npc_kill_by(1, 0, "Belsin");
        }
        // `QuickSpawnItem` → `GetItem` (`Player.cs:7157-7186`, `:39754-39762`):
        // the banner's `useStyle` is 1, so the empty hotbar arm takes it
        // BEFORE any world drop.
        let granted = claim_banner(&mut app, 69, 1);
        assert_eq!(granted, 1);
        assert_eq!(app.banners.claimable(69), 0);
        assert_eq!(app.mouse_item.count, 0, "the closed inventory takes nothing");
        assert_eq!((app.inventory[0].kind, app.inventory[0].count), (1683, 1));
        assert!(app.items.is_empty(), "nothing overflowed — the hotbar took it");
        // A FULL inventory: `GetItem` returns the whole remainder, so
        // `GetOrDropItem`'s `Item.RequestNewItem` drops it at the centre.
        for s in app.inventory.iter_mut() {
            // Full Dirt stacks: no merge, no empty slot.
            *s = crate::item::ItemSlot { kind: 2, name: "", count: 9999, prefix: 0 };
        }
        app.banners.load_claimable_pairs([(69, 1)]);
        let granted = claim_banner(&mut app, 69, 1);
        assert_eq!(granted, 1);
        let drop = app
            .items
            .iter()
            .find(|d| d.kind == 1683)
            .expect("the overflow drops the banner");
        assert_eq!(drop.count, 1);
        // `worldItem.Center = player.Center` (`Item.cs:41928`): the 16×16 box
        // top-left is centre - (8, 8), so its centre lands on the player centre.
        let centre = app.player.as_ref().unwrap().center();
        let box_centre = drop.center();
        assert!(
            (box_centre.x - centre.0).abs() < 1e-3 && (box_centre.y - centre.1).abs() < 1e-3,
            "the overflow box is centred on the player ({box_centre:?} vs {centre:?})"
        );
        // `ReserveForLocalPlayer` sets `enemyGrabDelayTime = 100` (`Item.cs:41949-41952`).
        assert_eq!(drop.enemy_grab_delay_time, 100);
        // The claim runs in the draw pass (outside every `SwapRandom`), so the
        // overflow's scatter rides the bare `Main.rand` = `rngs.global()`: the
        // banner 1683 is non-prefixable, so the drop pays exactly the TWO
        // integer lattice draws (`Item.cs:41941-41942`) and nothing else —
        // `Prefix(-1)`/`Prefix(0)`'s `CanHavePrefixes` gate draws none.
        let mut witness = app.rngs.global().clone();
        let _r1 = witness.next_range(-30, 31);
        let _r2 = witness.next_range(-40, -15);
        let mut twin = app.rngs.global().clone();
        crate::world_sim::items::spawn_inventory_overflow_drop(
            &mut Vec::new(),
            &mut twin,
            1683,
            1,
            glam::Vec2::new(0.0, 0.0),
            0,
        );
        assert_eq!(
            twin, witness,
            "the overflow paid exactly the two scatter draws on the global stream"
        );
    }
}
