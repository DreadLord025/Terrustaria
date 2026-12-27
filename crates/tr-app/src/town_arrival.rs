//! The town NPC arrival gates — `Main.UpdateTime_SpawnTownNPCs`
//! (`Main.cs:67383-67957`).
//!
//! The vanilla checks every `7200 / WorldGen.GetWorldUpdateRate()` ticks
//! (`:67389-67396`): it counts the live residents of each town type, clears
//! `Main.townNPCCanSpawn`, sets one `canSpawn` entry per kind whose condition
//! holds *and* which has no resident yet (`:67641-67797`), and then picks the
//! first entry of a fixed priority ladder into
//! `WorldGen.prioritizedTownNPCType` (`:67798-67954`). The consumer
//! (`WorldGen.IsThereASpawnablePrioritizedTownNPC`, `WorldGen.cs:4788-4826`)
//! walks the `canSpawn` table in type order and returns the first kind whose
//! room is ready, preferring `prioritizedTownNPCType`.
//!
//! The port used to fold this whole machine into a per-2-second block of
//! ~25 separate `if` gates with per-kind magic spawn offsets
//! (`world_sim/npcs.rs`), which could not express the vanilla's ordering, its
//! two-minute cadence or its "one arrival per check" rule. This module is the
//! verbatim port: [`update_time_spawn_town_npcs`] is the C# function, and the
//! caller only places the returned kind (`WorldGen.SpawnTownNPC`).

use crate::item::ItemSlot;
use crate::npc::{Npc, NpcKind};
use tr_core::world::World;

/// `NPCID.Count` (`Main.townNPCCanSpawn`'s length).
pub(crate) const NPCID_COUNT: usize = 697;

/// The town kinds the port can actually place, in the exact order of the C#
/// priority ladder (`Main.cs:67798-67955`). Every entry beyond the ladder's
/// first few is only reachable once its own condition holds. W4-f43b: the
/// eleven g10 town-pet kinds join at the ladder's tail seats
/// (`Main.cs:67907-67954` — Princess, Copper, Blue, Green, Old, Purple,
/// RED, Yellow, RAINBOW, Bunny, Cat, Dog; the Red-before-Rainbow quirk is
/// the C# order, NOT the canSpawn write order). I8-6 adds the six missing
/// seller seats at their C# ladder positions: Steampunker 178 after the
/// Witch Doctor (`:67843`), Cyborg 209 after the Angler (`:67855`), Pirate
/// 229 after the Cyborg (`:67859`), Santa 142 after the Party Girl
/// (`:67883`), Bartender 550 after Santa (`:67887`), Truffle 160 after the
/// Tax Collector (`:67899`). The Travelling Merchant (368) has no C# ladder
/// arm (his arrival is the separate travel system) but keeps a canSpawn seat
/// at the tail for the table's `condition_holds` fallback.
pub(crate) const LADDER: [NpcKind; 38] = [
    NpcKind::Guide,
    NpcKind::Merchant,
    NpcKind::Nurse,
    NpcKind::ArmsDealer,
    NpcKind::GoblinTinkerer,
    NpcKind::Wizard,
    NpcKind::Dryad,
    NpcKind::Demolitionist,
    NpcKind::WitchDoctor,
    NpcKind::Steampunker,
    NpcKind::Mechanic,
    NpcKind::Angler,
    NpcKind::Cyborg,
    NpcKind::Pirate,
    NpcKind::Clothier,
    NpcKind::Stylist,
    NpcKind::DyeTrader,
    NpcKind::Painter,
    NpcKind::PartyGirl,
    NpcKind::SantaClaus,
    NpcKind::DD2Bartender,
    NpcKind::Golfer,
    NpcKind::TaxCollector,
    NpcKind::Truffle,
    NpcKind::Zoologist,
    NpcKind::Princess,
    // `Main.cs:67911-67954` — the pet/slime tail (W4-f43b).
    NpcKind::TownSlimeCopper,
    NpcKind::TownSlimeBlue,
    NpcKind::TownSlimeGreen,
    NpcKind::TownSlimeOld,
    NpcKind::TownSlimePurple,
    NpcKind::TownSlimeRed,
    NpcKind::TownSlimeYellow,
    NpcKind::TownSlimeRainbow,
    NpcKind::TownBunny,
    NpcKind::TownCat,
    NpcKind::TownDog,
    NpcKind::TravellingMerchant,
];

/// `Main.checkForSpawns`, `Main.townNPCCanSpawn` and
/// `WorldGen.prioritizedTownNPCType` — the three statics the C# function
/// carries between ticks.
#[derive(Debug)]
pub(crate) struct ArrivalState {
    /// `Main.checkForSpawns`: the tick counter against the 7200 gate.
    pub(crate) check_for_spawns: i32,
    /// `WorldGen.prioritizedTownNPCType`, as a kind.
    pub(crate) prioritized: Option<NpcKind>,
    /// `Main.townNPCCanSpawn`, indexed by [`LADDER`] position so the table
    /// stays checkable in the ladder's order (`NpcKind` has no stable index).
    pub(crate) can_spawn: [bool; LADDER.len()],
}

impl Default for ArrivalState {
    fn default() -> Self {
        Self::new()
    }
}

impl ArrivalState {
    pub(crate) fn new() -> Self {
        Self {
            check_for_spawns: 0,
            prioritized: None,
            can_spawn: [false; LADDER.len()],
        }
    }

    /// `Main.townNPCCanSpawn[type]`.
    pub(crate) fn can_spawn(&self, kind: NpcKind) -> bool {
        LADDER
            .iter()
            .position(|k| *k == kind)
            .is_some_and(|i| self.can_spawn[i])
    }

    /// `Main.townNPCCanSpawn[type] = true` — the table write
    /// (`Main.cs:67641-67797`); a kind outside the LADDER has no entry.
    pub(crate) fn set_can_spawn(&mut self, kind: NpcKind) {
        if let Some(i) = LADDER.iter().position(|k| *k == kind) {
            self.can_spawn[i] = true;
        }
    }

    /// `Main.townNPCCanSpawn[type] = false` — the resident clear
    /// (`WorldGen.cs:4809`, `:5363`, `:5472`).
    pub(crate) fn clear_can_spawn(&mut self, kind: NpcKind) {
        if let Some(i) = LADDER.iter().position(|k| *k == kind) {
            self.can_spawn[i] = false;
        }
    }
}

/// `ItemID.Sets.ItemsThatCountAsBombsForDemolitionistToSpawn`
/// (`ItemID.cs:66`) — the bomb/bomb-adjacent ids the Demolitionist's gate
/// scans for.
pub(crate) const BOMB_IDS: [u16; 21] = [
    168, 2586, 3116, 166, 235, 3115, 167, 2896, 3547, 3196, 4423, 1130, 1168, 4824, 4825, 4826,
    4827, 4908, 4909, 5594, 5595,
];

/// `AmmoID.Bullet` (`AmmoID.cs:122`).
pub(crate) const AMMOID_BULLET: i32 = 97;

/// `Player.inventory[0..58]` in the C# index order (A03-0010 /
/// `NPC.cs:7114-7250`): the 50-slot grid, the four coin slots
/// (`equip.coins`, `inventory[50..53]`) and the four ammo slots
/// (`equip.ammo`, `inventory[54..57]`). Every `SpawnAllowed_*` gate below
/// scans all 58 slots, while the port keeps coins/ammo split out of
/// `App.inventory`; the caller chains them through this helper.
pub(crate) fn carry_slots(
    inventory: &[ItemSlot],
    coins: &[ItemSlot],
    ammo: &[ItemSlot],
) -> Vec<ItemSlot> {
    inventory.iter().chain(coins).chain(ammo).copied().collect()
}

/// A03-0045 / `NPC.cs:7107-7252`: every `SpawnAllowed_*` loop walks all 255
/// `Main.player` slots (`if (!player.active) continue;` / `player.active`),
/// not only the local player. On a host each connected peer is an entry of
/// `app.remote_players` (presence is `active`, dead peers included) holding
/// `max_hp` (`statLifeMax`) and the `5 PlayerInventory` `PlayerItemSlotID`
/// map. This folds one active peer into the gate inputs the caller already
/// built for the local player:
/// - `max_hp` takes the maximum (`SpawnAllowed_Nurse`, `:7198-7205`);
/// - `carry` appends the peer's `inventory[0..58]` — grid 0..=49, coins
///   50..=53, ammo 54..=57 (the `for (j < 58)` loops of Demolitionist
///   `:7114`, ArmsDealer `:7139`, DyeTrader `:7164`, Merchant `:7224`). The
///   Merchant's copper total is cumulative over the players (`num2` sits
///   outside the player loop, `:7216`), so one appended slice keeps the
///   exact sum;
/// - `equipped_dyes` appends `GetEffectiveDye(0..10)` (`Player.cs:5739-5761`:
///   the live dye 79..=88, else the first favorited loadout dye at
///   920/950/980 + slot) and the five `miscDyes` (94..=98) for
///   `SpawnAllowed_DyeTrader` `:7172-7187`.
pub(crate) fn fold_peer_gates(
    max_hp: &mut i32,
    carry: &mut Vec<ItemSlot>,
    equipped_dyes: &mut Vec<ItemSlot>,
    peer: &crate::net::PlayerNet,
) {
    // `PlayerItemSlotID`: `Dye0` = 79 (10 slots), `MiscDye0` = 94 (5 slots),
    // `Loadout1/2/3_Dye0` = 920/950/980.
    const DYE_0: i16 = 79;
    const MISC_DYE_0: i16 = 94;
    const LOADOUT_DYE_BASES: [i16; 3] = [920, 950, 980];
    let slot_of = |it: &crate::net::NetItem| -> ItemSlot {
        if it.kind <= 0 || it.stack <= 0 {
            crate::item::EMPTY_SLOT
        } else {
            ItemSlot {
                kind: it.kind as u16,
                count: it.stack as u32,
                prefix: it.prefix as u16,
                ..crate::item::EMPTY_SLOT
            }
        }
    };
    *max_hp = (*max_hp).max(peer.max_hp);
    // `player.inventory[0..58]`: 50 grid + 4 coins + 4 ammo.
    for i in 0..58i16 {
        if let Some(it) = peer.inventory.get(&i) {
            let slot = slot_of(it);
            if !slot.is_air() {
                carry.push(slot);
            }
        }
    }
    // `GetEffectiveDye(0..10)` (`Player.cs:5747-5761`).
    for k in 0..crate::inv::DYE as i16 {
        let live = peer
            .inventory
            .get(&(DYE_0 + k))
            .map(|it| slot_of(it))
            .filter(|s| !s.is_air());
        let effective = live.or_else(|| {
            LOADOUT_DYE_BASES.iter().find_map(|base| {
                let it = peer.inventory.get(&(*base + k))?;
                let s = slot_of(it);
                (!s.is_air() && it.favorited).then_some(s)
            })
        });
        if let Some(s) = effective {
            equipped_dyes.push(s);
        }
    }
    // `player.miscDyes[0..5]` (`:7180-7187`).
    for k in 0..5i16 {
        if let Some(it) = peer.inventory.get(&(MISC_DYE_0 + k)) {
            let s = slot_of(it);
            if !s.is_air() {
                equipped_dyes.push(s);
            }
        }
    }
}

/// `NPC.SpawnAllowed_Merchant` (`NPC.cs:7209-7246`): 5000 copper across the
/// inventory (`unlockedMerchantSpawn` overrides; the port has no unlock, so
/// the money is the whole gate). The copper sum itself is
/// [`crate::spawner::spawn_allowed_merchant`]'s — one implementation, whose
/// per-coin tests live with it.
pub(crate) fn spawn_allowed_merchant(inventory: &[ItemSlot]) -> bool {
    let pairs: Vec<(u16, u32)> = inventory
        .iter()
        .filter(|s| s.count > 0)
        .map(|s| (s.kind, s.count))
        .collect();
    crate::spawner::spawn_allowed_merchant(&pairs)
}

/// `NPC.SpawnAllowed_Nurse` (`NPC.cs:7192-7207`): any player at
/// `statLifeMax / 20 > 5`, i.e. above the 100-HP start.
pub(crate) fn spawn_allowed_nurse(max_hp: i32) -> bool {
    max_hp / 20 > 5
}

/// `NPC.SpawnAllowed_ArmsDealer` (`NPC.cs:7126-7149`): a bullet in hand —
/// either the ammo itself (`Item.ammo == AmmoID.Bullet`) or a weapon that
/// consumes it (`Item.useAmmo == AmmoID.Bullet`).
pub(crate) fn spawn_allowed_arms_dealer(inventory: &[ItemSlot]) -> bool {
    inventory.iter().filter(|s| s.count > 0).any(|s| {
        crate::registry::get(s.kind).is_some_and(|d| {
            d.ammo == AMMOID_BULLET || d.use_ammo == AMMOID_BULLET
        })
    })
}

/// `NPC.SpawnAllowed_Demolitionist` (`NPC.cs:7101-7124`): any item of the
/// `ItemsThatCountAsBombsForDemolitionistToSpawn` set.
pub(crate) fn spawn_allowed_demolitionist(inventory: &[ItemSlot]) -> bool {
    inventory
        .iter()
        .filter(|s| s.count > 0)
        .any(|s| BOMB_IDS.contains(&s.kind))
}

/// `NPC.SpawnAllowed_DyeTrader` (`NPC.cs:7151-7190`): an inventory item with
/// `item.dye > 0` (`ItemDef::dye`, e.g. Red Dye 1007) or one of the literal
/// dye-material / Strange Plant id bands (`NPC.cs:7167`), or an equipped dye
/// with `dye > 0` (`:7138-7153`, the `GetEffectiveDye`/`miscDyes` half).
/// I8-5: the `dye > 0` term was missing, so carrying any real dye never
/// opened the gate.
pub(crate) fn spawn_allowed_dye_trader(inventory: &[ItemSlot], equipped_dyes: &[ItemSlot]) -> bool {
    let is_dye_band = |kind: u16| (1107..=1120).contains(&kind) || (3385..=3388).contains(&kind);
    let is_dye = |kind: u16| {
        crate::registry::get(kind).is_some_and(|d| d.dye > 0) || is_dye_band(kind)
    };
    inventory.iter().filter(|s| s.count > 0).any(|s| is_dye(s.kind))
        || equipped_dyes
            .iter()
            .filter(|s| s.count > 0)
            .any(|s| crate::registry::get(s.kind).is_some_and(|d| d.dye > 0))
}

/// The live resident count per kind (`Main.cs:67404-67610`'s `num2..num40`).
fn resident_counts(npcs: &[Npc]) -> impl Fn(NpcKind) -> i32 + '_ {
    move |kind| npcs.iter().filter(|n| n.hp > 0 && n.kind == kind).count() as i32
}

/// Everything the gates read besides the residents.
pub(crate) struct ArrivalContext<'a> {
    pub(crate) world: &'a World,
    /// The `inventory[0..58]` carry span the `SpawnAllowed_*` gates scan.
    /// A03-0045: the caller appends each active host peer's carry
    /// (`fold_peer_gates`), so the gates read all active players like
    /// `NPC.cs:7107-7252`.
    pub(crate) inventory: &'a [ItemSlot],
    /// `GetEffectiveDye(0..10)` + `miscDyes[0..5]` (`NPC.cs:7172-7187`);
    /// the caller appends every active host peer's (`fold_peer_gates`).
    pub(crate) equipped_dyes: &'a [ItemSlot],
    /// `statLifeMax` — the maximum over the active players (`NPC.cs:7198-7205`).
    pub(crate) max_hp: i32,
    /// `Main.rand.Next(40) == 0` for the Party Girl's roll, evaluated once per
    /// check like the C# (`Main.cs:67626-67630`).
    pub(crate) party_roll: bool,
    /// `num40` — the live town-resident total, the `>= 8` / `>= 20` terms the
    /// C# reads inline (`Main.cs:67721`, `:67631`).
    pub(crate) residents: i32,
    /// `WorldGen.GetWorldUpdateRate()` (`WorldGen.cs:72824-72832`): the
    /// check interval is `7200 / rate` and a zero rate skips the whole
    /// function (`Main.cs:67385-67395`, W4-d119 phase 2b).
    pub(crate) world_update_rate: i32,
    /// `Main.GetBestiaryProgressReport().CompletionPercent`
    /// (`Main.cs:67618`, the Zoologist's `>= 0.1f` gate `:67737-67740` /
    /// `:67903-67906`, W4-d119 phase 2b). The vampire-seed lead term
    /// (`vampireSeed && !infectedSeed`, `:67737`) is wired too — see the
    /// Zoologist arm's `MicroSeedFlags::VAMPIRISM` test (a05-S05-093-2).
    pub(crate) bestiary_completion: f32,
    /// `BirthdayParty.GenuineParty` (`Main.cs:67636`) — flag8's first term,
    /// the TownSlimeGreen 678 gate (W4-d119 seal: the f41 census's remaining
    /// tail). NOT `PartyIsUp` — a manual monolith party does not open it.
    pub(crate) genuine_party: bool,
    /// W4-f43b: the census-tail flags (`town_arrival_pets::TailFlags`) — the
    /// bought trio, the eight slime unlocks, flag8's GenuineParty term, the
    /// season/anniversary overrides. The caller assembles them via
    /// `tail_flags_from_world` (the party/season inputs live on the App).
    pub(crate) tail: crate::town_arrival_pets::TailFlags,
    /// W4-f43b: flag9 precomputed over the LIVE roster
    /// (`town_arrival_pets::princess_flag9` with the by-id resident count) —
    /// the 24-type conjunction needs the full vanilla-id walk the per-kind
    /// `count` cannot give (unported types read 0, closing the roster term
    /// exactly as the C# would with those residents absent).
    pub(crate) princess_flag9: bool,
}

/// The `flag`/`flag2`… set of `Main.cs:67613-67640`, keyed by kind.
pub(crate) fn condition_holds(kind: NpcKind, ctx: &ArrivalContext<'_>) -> bool {
    let w = ctx.world;
    match kind {
        // `num6 < 1` — the Guide is the unconditional one (`:67641`).
        NpcKind::Guide => true,
        // W4-f45: the `unlocked*Spawn` overrides short-circuit the gates
        // (`NPC.SpawnAllowed_*`, `NPC.cs:7103/7128/7153/7194/7211`).
        NpcKind::Merchant => w.unlocked_merchant_spawn || spawn_allowed_merchant(ctx.inventory),
        // `flag3 && num3 < 1 && num2 > 0`: the Nurse needs a resident
        // Merchant as well as the life gate (`:67649`).
        NpcKind::Nurse => w.unlocked_nurse_spawn || spawn_allowed_nurse(ctx.max_hp),
        NpcKind::ArmsDealer => {
            w.unlocked_arms_dealer_spawn || spawn_allowed_arms_dealer(ctx.inventory)
        }
        // `num4 < 1` and any of the first three bosses (or the infected
        // seed): `(infectedSeed || downedBoss1 || downedBoss2 ||
        // downedBoss3) && num4 < 1` (`:67657-67660`).
        NpcKind::Dryad => {
            w.micro_seeds
                .contains(tr_core::seeds::MicroSeedFlags::WORLD_IS_INFECTED)
                || w.downed_eoc
                || w.downed_eow
                || w.downed_skeletron
        }
        // `flag5 && num2 > 0` — the Demolitionist also wants a Merchant.
        NpcKind::Demolitionist => {
            w.unlocked_demolitionist_spawn || spawn_allowed_demolitionist(ctx.inventory)
        }
        NpcKind::Clothier => w.downed_skeletron,
        NpcKind::GoblinTinkerer => w.saved_goblin,
        NpcKind::Wizard => w.saved_wizard,
        NpcKind::Mechanic => w.saved_mech,
        NpcKind::WitchDoctor => w.downed_queen_bee,
        // I8-6 (`Main.cs:67697`): the tenth-anniversary override or any mech
        // boss. NOTE the ladder arm (`:67843`) omits the anniversary term —
        // [`ladder_condition_holds`] keeps that asymmetry.
        NpcKind::Steampunker => {
            (w.seeds.contains(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY)
                && !w.seeds.contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY))
                || w.downed_mech_boss_any()
        }
        NpcKind::Angler => w.saved_angler,
        // I8-6 (`Main.cs:67717-67719`/`:67855-67857`).
        NpcKind::Cyborg => w.hard_mode && w.downed_plant_boss,
        // I8-6 (`Main.cs:67709-67711`/`:67859-67861`).
        NpcKind::Pirate => w.downed_pirates,
        NpcKind::Stylist => w.saved_stylist,
        NpcKind::TaxCollector => w.saved_tax_collector,
        NpcKind::Golfer => w.saved_golfer,
        // I8-6 (`Main.cs:67713-67715`/`:67899-67901`): hardmode — the
        // mushroom-house condition rides `CheckSpecialTownNPCSpawningConditions`
        // inside `IsThereASpawnablePrioritizedTownNPC`/`SpawnTownNPC`.
        NpcKind::Truffle => w.hard_mode,
        // W4-f45: `unlockedDyeTraderSpawn` OR the gate (`NPC.SpawnAllowed_DyeTrader`).
        // W4-d119 phase 2b adds the four-resident term (`Main.cs:67701-67704`).
        // c2371: the resident term is ANDed OUTSIDE `flag4` in both the
        // canSpawn table (`:67701` `if (flag4 && num16 < 1 && num40 >= 4)`)
        // and the ladder (`:67871` `((num42 == 0 && num40 >= 4) & flag4)`),
        // so the unlock does NOT bypass it.
        NpcKind::DyeTrader => {
            (w.unlocked_dye_trader_spawn
                || spawn_allowed_dye_trader(ctx.inventory, ctx.equipped_dyes))
                && ctx.residents >= 4
        }
        // `num40 >= 8` residents (`:67721`).
        NpcKind::Painter => ctx.residents >= 8,
        // `flag7 = (rand.Next(40) == 0) && num40 >= 20`, with
        // `unlockedPartyGirlSpawn` forcing the flag true (`:67626-67640`).
        NpcKind::PartyGirl => {
            (ctx.party_roll && ctx.residents >= 20) || w.unlocked_party_girl
        }
        // I8-6 (`Main.cs:67693-67695`/`:67883-67885`): Frost Moon downed and
        // the Christmas season (`Main.xMas`, the tail's resolved flag).
        NpcKind::SantaClaus => ctx.tail.downed_frost && ctx.tail.x_mas,
        // I8-6 (`Main.cs:67729-67731`/`:67887-67889`).
        NpcKind::DD2Bartender => w.saved_bartender,
        // `Main.cs:67737-67740`: `(vampireSeed && !infectedSeed) ||
        // bestiary >= 0.1` — both terms wired (the vampire one rides
        // `MicroSeedFlags::VAMPIRISM`, the ladder arm `:67903-67906` keeps
        // the bestiary term alone, hence the pre-ladder seat below).
        NpcKind::Zoologist => {
            (w.micro_seeds
                .contains(tr_core::seeds::MicroSeedFlags::VAMPIRISM)
                && !w
                    .micro_seeds
                    .contains(tr_core::seeds::MicroSeedFlags::WORLD_IS_INFECTED))
                || ctx.bestiary_completion >= 0.1
        }
        // W4-f43b — flag9's full form (`Main.cs:67785-67793`): ALL 24 roster
        // types resident, OR the tenth-anniversary override (unless
        // getGoodWorld), OR the debug unlock. W4-f39 supplies the anniversary
        // term; the base `unlocked_princess` stands.
        NpcKind::Princess => {
            w.unlocked_princess
                || ctx.princess_flag9
                || (w.seeds.contains(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY)
                    && !w.seeds.contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY))
        }
        NpcKind::TravellingMerchant => false,
        // W4-f43b — the census tail's pet/slime arms
        // (`Main.cs:67741-67784`), through the pure `tail_can_spawn` rows.
        NpcKind::TownCat => ctx.tail.bought_cat,
        NpcKind::TownDog => ctx.tail.bought_dog,
        NpcKind::TownBunny => ctx.tail.bought_bunny,
        NpcKind::TownSlimeBlue => ctx.tail.unlocked_slime_blue,
        // flag8 = GenuineParty || unlockedSlimeGreenSpawn (`:67636-67640`).
        // One source: `ctx.genuine_party` (the same field `slime_green_can_spawn`
        // and the C# flag8 use).
        NpcKind::TownSlimeGreen => ctx.genuine_party || ctx.tail.unlocked_slime_green,
        NpcKind::TownSlimeOld => ctx.tail.unlocked_slime_old,
        NpcKind::TownSlimePurple => ctx.tail.unlocked_slime_purple,
        NpcKind::TownSlimeRainbow => ctx.tail.unlocked_slime_rainbow,
        NpcKind::TownSlimeRed => ctx.tail.unlocked_slime_red,
        NpcKind::TownSlimeYellow => ctx.tail.unlocked_slime_yellow,
        NpcKind::TownSlimeCopper => ctx.tail.unlocked_slime_copper,
        _ => false,
    }
}

/// The ladder arm's predicate where it diverges from the canSpawn one: the
/// Steampunker's tenth-anniversary term opens `townNPCCanSpawn[178]`
/// (`Main.cs:67697`) but the ladder arm (`:67843`) reads only
/// `downedMechBossAny`. Every other arm shares [`condition_holds`]. (The
/// vampire-seed Zoologist pre-ladder seat and the infected-seed Dryad one
/// both live in [`update_time_spawn_town_npcs`].)
fn ladder_condition_holds(kind: NpcKind, ctx: &ArrivalContext<'_>) -> bool {
    match kind {
        NpcKind::Steampunker => ctx.world.downed_mech_boss_any(),
        _ => condition_holds(kind, ctx),
    }
}

/// `flag8` (`Main.cs:67636-67640`): `BirthdayParty.GenuineParty`, forced true
/// by `NPC.unlockedSlimeGreenSpawn`. The TownSlimeGreen 678 gate — the
/// canSpawn arm (`:67757-67760`, `flag8 && num32 < 1`) and the ladder arm
/// (`:67919-67922`, `((num42 == 0) & flag8) && num32 < 1`, the C#'s
/// non-short-circuit `&`; both sides are pure so the shape is behaviourally
/// identical to `&&`). ZERO draws.
///
/// The `town_arrival_pets::tail_can_spawn`/`pet_slime_princess_ladder_tail`
/// rows carry the same `flag8` (`TailFlags.genuine_party ||
/// TailFlags.unlocked_slime_green`); the live arrival gate is
/// `condition_holds(TownSlimeGreen)` (TownSlimeGreen is in `LADDER` and reads
/// `ctx.genuine_party`), and this pair stays the witness helper for `flag8`.
#[allow(dead_code)]
pub(crate) fn slime_green_flag8(genuine_party: bool, unlocked_slime_green: bool) -> bool {
    genuine_party || unlocked_slime_green
}

/// The 678 canSpawn/ladder gate: `flag8 && num32 < 1`
/// (`Main.cs:67757-67760`/`:67919-67922`). `count_678` is the live
/// TownSlimeGreen resident count and `unlocked_slime_green` the
/// `NPC.unlockedSlimeGreenSpawn` flag. Reads the same `ctx.genuine_party` as
/// `condition_holds(TownSlimeGreen)`; the live resident term is the caller's
/// `count(TownSlimeGreen) < 1` in `update_time_spawn_town_npcs`.
#[allow(dead_code)]
pub(crate) fn slime_green_can_spawn(
    ctx: &ArrivalContext<'_>,
    unlocked_slime_green: bool,
    count_678: i32,
) -> bool {
    slime_green_flag8(ctx.genuine_party, unlocked_slime_green) && count_678 < 1
}

/// `Main.UpdateTime_SpawnTownNPCs` (`Main.cs:67383-67957`).
///
/// Returns the type the C# parks in `WorldGen.prioritizedTownNPCType` once the
/// ladder has a winner, or `None` while the 7200-tick gate is closed, the
/// server gate blocks it (`Main.netMode == 1` is the client; the port's client
/// never runs this), or nothing is eligible.
///
/// The caller owns the placement: the vanilla feeds the result to
/// `WorldGen.IsThereASpawnablePrioritizedTownNPC`/`SpawnTownNPC`, which needs a
/// finished, furnished room (`town::quick_find_home` in the port).
/// The C# ladder has no room term (`Main.cs:67798-67954`): it parks the
/// first open `townNPCCanSpawn` entry in `prioritizedTownNPCType` and the
/// room is judged later by the consumer (`HasRoomQuick`,
/// `WorldGen.cs:4812`).
pub(crate) fn update_time_spawn_town_npcs(
    state: &mut ArrivalState,
    ctx: &ArrivalContext<'_>,
    npcs: &[Npc],
) -> Option<NpcKind> {
    // `:67389-67396` — the client early return (the caller gates it), the
    // rate-0 skip and the tick gate: `checkForSpawns < 7200 /
    // worldUpdateRate` (W4-d119 phase 2b — the landed core folded the rate
    // to 1; the journey time-rate slider / all-asleep x5 now divide it).
    if ctx.world_update_rate <= 0 {
        return None;
    }
    state.check_for_spawns += 1;
    if state.check_for_spawns < 7200 / ctx.world_update_rate {
        return None;
    }
    state.check_for_spawns = 0;

    let count = resident_counts(npcs);
    state.can_spawn = [false; LADDER.len()];

    // `:67641-67797` — the canSpawn table. The C# sets an entry when the
    // condition holds AND the kind has no resident yet.
    for (i, kind) in LADDER.iter().enumerate() {
        if count(*kind) < 1 && condition_holds(*kind, ctx) {
            state.can_spawn[i] = true;
        }
    }
    // The two gates that also require another resident (`:67649`, `:67661`).
    state.can_spawn[LADDER_POS_NURSE] &= count(NpcKind::Merchant) > 0;
    state.can_spawn[LADDER_POS_DEMOLITIONIST] &= count(NpcKind::Merchant) > 0;
    // `:67785-67797` — the Princess flag9 roster is live through
    // `ctx.princess_flag9` (`town_arrival_pets::princess_flag9`, wired in
    // `condition_holds`; Princess is in `LADDER`). The Zoologist's bestiary
    // term is wired above.
    // `:67757-67760` — the TownSlimeGreen 678 flag8 arm is live too:
    // `NpcKind::TownSlimeGreen` sits in `LADDER` and `condition_holds` reads
    // `ctx.genuine_party || ctx.tail.unlocked_slime_green` — the same flag8
    // as `slime_green_can_spawn` above (ONE gate).

    // `:67798-67802` — the pre-ladder seat: `num42 == 0 && infectedSeed &&
    // num4 < 1` parks the Dryad (20) BEFORE every ladder arm, ahead of the
    // Guide's seat (`:67807-67810`). The ladder's own Dryad arm (`:67831`)
    // carries only the three bosses, so the seed needs this seat.
    if count(NpcKind::Dryad) < 1
        && ctx
            .world
            .micro_seeds
            .contains(tr_core::seeds::MicroSeedFlags::WORLD_IS_INFECTED)
    {
        state.prioritized = Some(NpcKind::Dryad);
        return Some(NpcKind::Dryad);
    }

    // `:67803-67806` — the vampire seat: `num42 == 0 && vampireSeed &&
    // !infectedSeed && num27 < 1` parks the Zoologist (633) right after the
    // Dryad's seat and before the Guide's (`:67807-67810`). The ladder's own
    // arm (`:67903-67906`) carries the bestiary term only, so the seed needs
    // this seat. ZERO draws.
    if count(NpcKind::Zoologist) < 1
        && ctx
            .world
            .micro_seeds
            .contains(tr_core::seeds::MicroSeedFlags::VAMPIRISM)
        && !ctx
            .world
            .micro_seeds
            .contains(tr_core::seeds::MicroSeedFlags::WORLD_IS_INFECTED)
    {
        state.prioritized = Some(NpcKind::Zoologist);
        return Some(NpcKind::Zoologist);
    }

    // `:67798-67954` — the priority ladder: the first eligible kind wins.
    // The C# picks purely on the condition table; no room term
    // (`WorldGen.cs:4812` is the consumer's `HasRoomQuick`). The winner is
    // parked in `prioritizedTownNPCType` even when no room is ready. The
    // Zoologist's canSpawn table entry also carries the vampire term
    // (`:67737-67740`); his ladder arm reads the bestiary term only. The
    // Princess's flag9 IS live (W4-f43b — `ctx.princess_flag9`, the full
    // 24-type roster walk + the anniversary/unlock overrides).
    for (i, kind) in LADDER.iter().enumerate() {
        if state.can_spawn[i] && ladder_condition_holds(*kind, ctx) {
            state.prioritized = Some(*kind);
            return Some(*kind);
        }
    }
    state.prioritized = None;
    None
}

const LADDER_POS_NURSE: usize = 2;
const LADDER_POS_DEMOLITIONIST: usize = 7;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item::EMPTY_SLOT;

    fn slot(kind: u16, count: u32) -> ItemSlot {
        ItemSlot {
            kind,
            count,
            ..EMPTY_SLOT
        }
    }

    fn ctx<'a>(world: &'a World, inventory: &'a [ItemSlot]) -> ArrivalContext<'a> {
        ArrivalContext {
            world,
            inventory,
            equipped_dyes: &[],
            max_hp: 100,
            party_roll: false,
            residents: 1,
            world_update_rate: 1,
            bestiary_completion: 0.0,
            genuine_party: false,
            tail: crate::town_arrival_pets::tail_flags_from_world(world, false, false),
            princess_flag9: world.unlocked_princess,
        }
    }

    /// `Main.cs:67389-67396`: the check runs every 7200 ticks and then resets
    /// the counter (`state.check_for_spawns` is the live countdown, so it is 0
    /// on every tick between checks too).
    #[test]
    fn the_arrival_check_runs_every_seven_thousand_two_hundred_ticks() {
        let world = World::new("t".into(), 50, 50);
        let inv = [slot(71, 5000)];
        let npcs = Vec::new();
        let mut state = ArrivalState::new();
        // A prior check's parked winner must be overwritten by the new check.
        state.prioritized = Some(NpcKind::TravellingMerchant);
        let mut checks = 0;
        for _ in 0..7200 {
            update_time_spawn_town_npcs(&mut state, &ctx(&world, &inv), &npcs);
            if state.prioritized != Some(NpcKind::TravellingMerchant) {
                checks += 1;
            }
        }
        assert_eq!(checks, 1, "one check per 7200 ticks");
        assert_eq!(state.check_for_spawns, 0, "the counter resets on the check");
        assert_eq!(
            state.prioritized,
            Some(NpcKind::Guide),
            "the check overwrites prioritized with the new winner"
        );
    }

    /// `NPC.cs:7215-7240`: the Merchant's 5000-copper gate (through the
    /// inventory adapter — the coin maths itself is `spawner`'s).
    #[test]
    fn the_merchant_gate_counts_the_coins() {
        assert!(!spawn_allowed_merchant(&[slot(71, 4999)]));
        assert!(spawn_allowed_merchant(&[slot(71, 5000)]));
        assert!(spawn_allowed_merchant(&[slot(73, 1)]), "one gold coin");
        assert!(!spawn_allowed_merchant(&[EMPTY_SLOT]));
    }

    /// `NPC.cs:7192-7207`: `statLifeMax / 20 > 5` — above the 100-HP start.
    #[test]
    fn the_nurse_gate_is_the_life_maximum() {
        assert!(!spawn_allowed_nurse(100), "the starting 100 HP waits");
        assert!(spawn_allowed_nurse(120), "a life crystal opens it");
    }

    /// W4-f39: `Main.cs:67786-67789` — the tenth-anniversary world (not
    /// getGood) forces the Princess's `flag9` true, so she arrives without
    /// the full town roster; the getGood seed cancels it.
    #[test]
    fn w4_f39_the_anniversary_world_opens_the_princess_arrival() {
        let mut w = World::new("t".into(), 50, 50);
        let inv: [ItemSlot; 0] = [];
        // A classic world: the Princess waits for the roster (closed here).
        assert!(!condition_holds(NpcKind::Princess, &ctx(&w, &inv)));
        // The anniversary seed opens her.
        w.seeds.insert(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY);
        assert!(condition_holds(NpcKind::Princess, &ctx(&w, &inv)));
        // getGood cancels the anniversary term (`!Main.getGoodWorld`).
        w.seeds.insert(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
        assert!(!condition_holds(NpcKind::Princess, &ctx(&w, &inv)));
        // The debug unlock still opens her regardless.
        w.unlocked_princess = true;
        assert!(condition_holds(NpcKind::Princess, &ctx(&w, &inv)));
    }

    /// `NPC.cs:7126-7149`: a bullet or a bullet-firing weapon.
    #[test]
    fn the_arms_dealer_gate_wants_a_bullet() {
        // 97 = the Musket Ball (`AmmoID.Bullet`), 96 = the Musket (uses it).
        let ball = [slot(97, 20)];
        assert!(
            spawn_allowed_arms_dealer(&ball),
            "the ammo itself (`Item.ammo`)"
        );
        let musket = [slot(96, 1)];
        assert!(
            spawn_allowed_arms_dealer(&musket),
            "a weapon that consumes it (`Item.useAmmo`)"
        );
        assert!(!spawn_allowed_arms_dealer(&[slot(1, 99)]), "dirt is not a gun");
    }

    /// `NPC.cs:7101-7124` over the `ItemsThatCountAsBombsForDemolitionistToSpawn`
    /// set (`ItemID.cs:66`): 166 = Bomb (`ItemID.cs:1876`), 167 = Dynamite
    /// (`:1878`), 4824 = WetBomb (`:11192`).
    #[test]
    fn the_demolitionist_gate_wants_a_bomb() {
        assert!(spawn_allowed_demolitionist(&[slot(166, 1)]), "a bomb");
        assert!(spawn_allowed_demolitionist(&[slot(167, 1)]), "a dynamite");
        assert!(spawn_allowed_demolitionist(&[slot(4824, 1)]), "a wet bomb");
        assert!(!spawn_allowed_demolitionist(&[slot(71, 999)]), "coins are not");
    }

    /// I8-5: `SpawnAllowed_DyeTrader`'s `item.dye > 0` term (`NPC.cs:7167`).
    /// Red Dye 1007 sits outside both literal id bands, so only the dye field
    /// opens the gate; the equipped half reads only `dye > 0` (`:7138-7153`).
    #[test]
    fn the_dye_trader_gate_reads_item_dye() {
        let red = [slot(1007, 1)];
        assert!(
            spawn_allowed_dye_trader(&red, &[]),
            "Red Dye 1007 carries dye = 1"
        );
        assert!(
            !spawn_allowed_dye_trader(&[slot(1, 1)], &[]),
            "dirt is not a dye"
        );
        assert!(
            spawn_allowed_dye_trader(&[], &[slot(1007, 1)]),
            "an equipped dye opens the gate too"
        );
        assert!(!spawn_allowed_dye_trader(&[], &[slot(1, 1)]));
    }

    /// I8-5 second half — `NPC.cs:7172-7187`: the equipped loops (the
    /// `GetEffectiveDye(0..10)` and `miscDyes(0..5)` halves the caller hands
    /// over as one slice) read ONLY `stack > 0 && dye > 0` — no id band.
    /// The last misc slot opens the gate; an empty-but-dyed slot does not;
    /// a band item with `dye == 0` in an equipped slot does not.
    #[test]
    fn the_dye_trader_gate_reads_the_misc_dye_tail() {
        // `GetEffectiveDye(0..10)` then `miscDyes(0..5)`: only miscDyes[4]
        // carries a real dye (Red Dye 1007, `dye = 1`).
        let mut equipped = vec![slot(0, 0); 10];
        equipped.extend([slot(0, 0); 4]);
        equipped.push(slot(1007, 1));
        assert!(
            spawn_allowed_dye_trader(&[], &equipped),
            "NPC.cs:7180-7186 — a miscDye with dye > 0 opens the gate"
        );
        // `item2.stack > 0` is required (`:7183`).
        assert!(!spawn_allowed_dye_trader(&[], &[slot(1007, 0)]));
        // The equipped half has no literal-band term: Sky Blue Flower 1109 is
        // in `1107..=1120` but `dye == 0`, so it stays closed (`:7175/:7183`).
        assert!(!spawn_allowed_dye_trader(&[], &[slot(1109, 1)]));
        // The same band item DOES open the inventory loop (`:7167`).
        assert!(spawn_allowed_dye_trader(&[slot(1109, 1)], &[]));
    }

    /// A03-0010 / `NPC.cs:7114-7250`: every `SpawnAllowed_*` scans
    /// `player.inventory[0..58]` — the 50-slot grid plus the four coin slots
    /// (`inventory[50..53]`, `equip.coins`) and four ammo slots
    /// (`inventory[54..57]`, `equip.ammo`). `carry_slots` rebuilds that
    /// C#-ordered span from the port's split arrays.
    #[test]
    fn a03_0010_coins_and_ammo_in_slots_50_to_57_open_the_gates() {
        let grid = [EMPTY_SLOT; 50];
        let mut coins = [EMPTY_SLOT; 4];
        coins[0] = slot(72, 50); // 50 silver = 5000 copper at `inventory[50]`
        let mut ammo = [EMPTY_SLOT; 4];
        ammo[3] = slot(97, 20); // Musket Balls at `inventory[57]`
        let carry = carry_slots(&grid, &coins, &ammo);
        assert_eq!(carry.len(), 58, "the C# 0..58 carry span");
        assert_eq!(carry[crate::inv::coin_slot_index(0)].kind, 72);
        assert_eq!(carry[crate::inv::ammo_slot_index(3)].kind, 97);
        // The 50-slot grid alone keeps the gates shut; the coin/ammo tail opens them.
        assert!(!spawn_allowed_merchant(&grid));
        assert!(spawn_allowed_merchant(&carry), "Merchant reads coin slot 50");
        assert!(
            spawn_allowed_arms_dealer(&carry),
            "ArmsDealer reads ammo slot 57"
        );
        // Demolitionist and DyeTrader scan the same 0..58 span in C#.
        let mut coin_bomb = [EMPTY_SLOT; 4];
        coin_bomb[3] = slot(166, 1); // a Bomb at `inventory[53]`
        let mut ammo_dye = [EMPTY_SLOT; 4];
        ammo_dye[2] = slot(1007, 1); // Red Dye at `inventory[56]`
        let tail = carry_slots(&grid, &coin_bomb, &ammo_dye);
        assert!(spawn_allowed_demolitionist(&tail));
        assert!(spawn_allowed_dye_trader(&tail, &[]));
        // The live condition table opens on the same carry span.
        let w = World::new("t".into(), 50, 50);
        assert!(condition_holds(NpcKind::Merchant, &ctx(&w, &carry)));
        assert!(condition_holds(NpcKind::ArmsDealer, &ctx(&w, &carry)));
    }

    /// A03-0045 / `NPC.cs:7107-7252`: the `SpawnAllowed_*` loops walk all 255
    /// active `Main.player` slots, not only the local player. `fold_peer_gates`
    /// folds a host peer (`PlayerNet`: `max_hp` = `statLifeMax`, `inventory` =
    /// the `5 PlayerInventory` `PlayerItemSlotID` map) into the gate inputs.
    #[test]
    fn a03_0045_peer_gates_open_the_npc_arrival() {
        use crate::net::{NetItem, PlayerNet};
        let ni = |kind: i16, stack: i16| NetItem {
            kind,
            stack,
            ..NetItem::default()
        };
        let world = World::new("t".into(), 50, 50);
        let local: [ItemSlot; 0] = [];
        let mut max_hp = 100;
        let mut carry: Vec<ItemSlot> = Vec::new();
        let mut dyes: Vec<ItemSlot> = Vec::new();
        let mut c = ctx(&world, &local);
        c.residents = 4; // the DyeTrader's `num40 >= 4` term (`Main.cs:67701`)
        assert!(!condition_holds(NpcKind::Nurse, &c));
        assert!(!condition_holds(NpcKind::Merchant, &c));
        assert!(!condition_holds(NpcKind::ArmsDealer, &c));
        assert!(!condition_holds(NpcKind::Demolitionist, &c));
        assert!(!condition_holds(NpcKind::DyeTrader, &c));

        // One remote peer: 120 HP, 49 silver + 99 copper = 4999 copper, a
        // Musket Ball in ammo slot 57 and a Bomb in grid slot 49.
        let mut peer = PlayerNet::default();
        peer.max_hp = 120;
        peer.inventory.insert(50, ni(72, 49)); // 49 silver = 4900 copper
        peer.inventory.insert(53, ni(71, 99)); // +99 copper = 4999 (short of 5000)
        peer.inventory.insert(57, ni(97, 20)); // Musket Ball (`inventory[57]`)
        peer.inventory.insert(49, ni(166, 1)); // Bomb (`inventory[49]`)
        fold_peer_gates(&mut max_hp, &mut carry, &mut dyes, &peer);
        assert_eq!(max_hp, 120, "the max statLifeMax over the active players");
        let c = ArrivalContext {
            max_hp,
            inventory: &carry,
            equipped_dyes: &dyes,
            residents: 4,
            ..ctx(&world, &local)
        };
        assert!(
            condition_holds(NpcKind::Nurse, &c),
            "the peer's 120 HP (`:7201`)"
        );
        assert!(
            condition_holds(NpcKind::ArmsDealer, &c),
            "the peer's ammo slot 57"
        );
        assert!(
            condition_holds(NpcKind::Demolitionist, &c),
            "the peer's grid bomb"
        );
        assert!(
            !condition_holds(NpcKind::Merchant, &c),
            "4999 copper still waits across the players"
        );
        assert!(!condition_holds(NpcKind::DyeTrader, &c), "no dye yet");

        // The Merchant's copper total is cumulative across the players
        // (`num2` sits outside the player loop, `NPC.cs:7216`): 1 copper on
        // a second peer reaches 5000.
        let mut peer2 = PlayerNet::default();
        peer2.inventory.insert(52, ni(71, 1));
        fold_peer_gates(&mut max_hp, &mut carry, &mut dyes, &peer2);
        let c = ArrivalContext {
            max_hp,
            inventory: &carry,
            equipped_dyes: &dyes,
            residents: 4,
            ..ctx(&world, &local)
        };
        assert!(
            condition_holds(NpcKind::Merchant, &c),
            "4900 + 99 + 1 = 5000"
        );

        // A dead peer is still `active` in C# (`SpawnAllowed_*` never reads
        // `statLife`), so its slots keep counting.
        let mut peer3 = PlayerNet::default();
        peer3.hp = 0;
        peer3.dead = true;
        peer3.inventory.insert(86, ni(1007, 1)); // Red Dye at Dye0 + 7
        fold_peer_gates(&mut max_hp, &mut carry, &mut dyes, &peer3);
        let c = ArrivalContext {
            max_hp,
            inventory: &carry,
            equipped_dyes: &dyes,
            residents: 4,
            ..ctx(&world, &local)
        };
        assert!(
            condition_holds(NpcKind::DyeTrader, &c),
            "the peer's live dye slot 86"
        );

        // `GetEffectiveDye(0..10)` (`Player.cs:5747-5761`) on a peer: a
        // loadout dye (920/950/980 + slot) counts only with the favourited
        // share bit when the live dye slot is air.
        let mut peer4 = PlayerNet::default();
        peer4.inventory.insert(952, ni(1007, 1)); // Loadout 1 dye slot 2
        let mut m4 = 100;
        let mut c4: Vec<ItemSlot> = Vec::new();
        let mut d4: Vec<ItemSlot> = Vec::new();
        fold_peer_gates(&mut m4, &mut c4, &mut d4, &peer4);
        assert!(
            !spawn_allowed_dye_trader(&c4, &d4),
            "an unshared loadout dye is not equipped"
        );
        peer4.inventory.insert(
            952,
            NetItem {
                favorited: true,
                ..ni(1007, 1)
            },
        );
        let mut m4 = 100;
        let mut c4: Vec<ItemSlot> = Vec::new();
        let mut d4: Vec<ItemSlot> = Vec::new();
        fold_peer_gates(&mut m4, &mut c4, &mut d4, &peer4);
        assert!(
            spawn_allowed_dye_trader(&c4, &d4),
            "the first favourited loadout dye counts"
        );
    }

    /// I8-6 — the six seller arrival arms the ladder was missing
    /// (`Main.cs:67693-67717` / the ladder twins `:67843-67899`).
    #[test]
    fn the_six_seller_arrival_arms_exist() {
        let mut w = World::new("t".into(), 50, 50);
        let inv: [ItemSlot; 0] = [];
        // Truffle (`:67713`/`:67899`): hardmode.
        assert!(!condition_holds(NpcKind::Truffle, &ctx(&w, &inv)));
        w.hard_mode = true;
        assert!(condition_holds(NpcKind::Truffle, &ctx(&w, &inv)));
        // Cyborg (`:67717`/`:67855`): hardmode + Plantera.
        assert!(!condition_holds(NpcKind::Cyborg, &ctx(&w, &inv)));
        w.downed_plant_boss = true;
        assert!(condition_holds(NpcKind::Cyborg, &ctx(&w, &inv)));
        // Pirate (`:67709`/`:67859`): downedPirates.
        assert!(!condition_holds(NpcKind::Pirate, &ctx(&w, &inv)));
        w.downed_pirates = true;
        assert!(condition_holds(NpcKind::Pirate, &ctx(&w, &inv)));
        // Steampunker (`:67697`/`:67843`): any mech boss.
        assert!(!condition_holds(NpcKind::Steampunker, &ctx(&w, &inv)));
        w.downed_mech_boss_any = true; // the stored byte the getter reads
        assert!(condition_holds(NpcKind::Steampunker, &ctx(&w, &inv)));
        assert!(ladder_condition_holds(NpcKind::Steampunker, &ctx(&w, &inv)));
        // Bartender (`:67729`/`:67887`): savedBartender.
        assert!(!condition_holds(NpcKind::DD2Bartender, &ctx(&w, &inv)));
        w.saved_bartender = true;
        assert!(condition_holds(NpcKind::DD2Bartender, &ctx(&w, &inv)));
        // Santa (`:67693`/`:67883`): downedFrost + the season (`Main.xMas`).
        assert!(!condition_holds(NpcKind::SantaClaus, &ctx(&w, &inv)));
        let mut c = ctx(&w, &inv);
        c.tail.downed_frost = true;
        c.tail.x_mas = true;
        assert!(condition_holds(NpcKind::SantaClaus, &c));
        // The anniversary term opens the Steampunker's canSpawn entry
        // (`:67697`) but NOT his ladder pick (`:67843`).
        let mut w2 = World::new("t".into(), 50, 50);
        w2.seeds.insert(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY);
        assert!(condition_holds(NpcKind::Steampunker, &ctx(&w2, &inv)));
        assert!(!ladder_condition_holds(
            NpcKind::Steampunker,
            &ctx(&w2, &inv)
        ));
    }

    /// The ladder's order is the C# one: the Guide first, then the Merchant,
    /// then the Nurse — and one check yields one kind.
    #[test]
    fn the_ladder_picks_one_kind_in_the_vanilla_order() {
        let mut world = World::new("t".into(), 50, 50);
        world.saved_golfer = true;
        let inv = [slot(71, 5000)];
        let mut state = ArrivalState::new();
        state.check_for_spawns = 7199;
        let npcs = Vec::new();
        // The Guide is eligible (no resident) and leads the ladder.
        assert_eq!(
            update_time_spawn_town_npcs(&mut state, &ctx(&world, &inv), &npcs),
            Some(NpcKind::Guide)
        );
        // With the Guide resident the Merchant's money opens his arm — he is
        // ahead of the flag-gated Golfer, which the old per-kind gates could
        // not express.
        let mut guide = Npc::new(NpcKind::Guide, 0.0, 0.0, 1, 0.0);
        guide.hp = guide.max_hp;
        let roster = vec![guide];
        state.check_for_spawns = 7199;
        assert_eq!(
            update_time_spawn_town_npcs(&mut state, &ctx(&world, &inv), &roster),
            Some(NpcKind::Merchant)
        );
        // The canSpawn table carries both open arms at that check.
        assert!(state.can_spawn(NpcKind::Merchant));
        assert!(
            state.can_spawn(NpcKind::Golfer),
            "the saved Golfer's arm stays open in the table"
        );
    }

    /// The Nurse and the Demolitionist want a resident Merchant as well as
    /// their own condition (`Main.cs:67649`, `:67661`).
    #[test]
    fn the_second_tier_gates_want_a_merchant_first() {
        let world = World::new("t".into(), 50, 50);
        let inv = [slot(71, 5000), slot(166, 1)];
        let mut state = ArrivalState::new();
        let npcs = Vec::new();
        let c = ArrivalContext {
            world: &world,
            inventory: &inv,
            equipped_dyes: &[],
            max_hp: 200,
            party_roll: false,
            residents: 1,
            world_update_rate: 1,
            bestiary_completion: 0.0,
            genuine_party: false,
            tail: crate::town_arrival_pets::tail_flags_from_world(&world, false, false),
            princess_flag9: world.unlocked_princess,
        };
        state.check_for_spawns = 7199;
        update_time_spawn_town_npcs(&mut state, &c, &npcs);
        assert!(
            !state.can_spawn(NpcKind::Nurse),
            "no Merchant, no Nurse — even with the life gate open"
        );
        assert!(!state.can_spawn(NpcKind::Demolitionist));
        // With the Merchant resident both open.
        let mut merchant = Npc::new(NpcKind::Merchant, 0.0, 0.0, 1, 0.0);
        merchant.hp = merchant.max_hp;
        let roster = vec![merchant];
        state.check_for_spawns = 7199;
        update_time_spawn_town_npcs(&mut state, &c, &roster);
        assert!(state.can_spawn(NpcKind::Nurse));
        assert!(state.can_spawn(NpcKind::Demolitionist));
    }

    /// A kind with a resident never re-opens (`count < 1` in every gate).
    #[test]
    fn a_resident_closes_his_own_gate() {
        let world = World::new("t".into(), 50, 50);
        let inv = [slot(71, 5000)];
        let mut state = ArrivalState::new();
        let mut merchant = Npc::new(NpcKind::Merchant, 0.0, 0.0, 1, 0.0);
        merchant.hp = merchant.max_hp;
        let roster = vec![merchant];
        state.check_for_spawns = 7199;
        update_time_spawn_town_npcs(&mut state, &ctx(&world, &inv), &roster);
        assert!(!state.can_spawn(NpcKind::Merchant));
    }

    /// W4-d119 phase 2b — `Main.cs:67385-67395`: the interval is
    /// `7200 / GetWorldUpdateRate()`; at rate 5 (all-asleep) the check fires
    /// on tick 1440, and at rate 0 (FreezeTime) the counter never advances.
    #[test]
    fn the_check_interval_divides_by_the_world_update_rate() {
        let world = World::new("t".into(), 50, 50);
        let inv = [slot(71, 5000)];
        let npcs = Vec::new();
        let mut state = ArrivalState::new();
        let mut c = ctx(&world, &inv);
        c.world_update_rate = 5;
        let mut checks = 0;
        for _ in 0..1440 {
            update_time_spawn_town_npcs(&mut state, &c, &npcs);
            if state.check_for_spawns == 0 {
                checks += 1;
            }
        }
        assert_eq!(checks, 1, "one check per 7200/5 = 1440 ticks");
        // Rate 0: the whole function skips before the counter increment.
        let mut state = ArrivalState::new();
        c.world_update_rate = 0;
        for _ in 0..7200 {
            assert!(update_time_spawn_town_npcs(&mut state, &c, &npcs).is_none());
        }
        assert_eq!(state.check_for_spawns, 0, "the frozen clock never counts");
    }

    /// W4-d119 phase 2b — `Main.cs:67701-67704`: the DyeTrader's gate needs
    /// `num40 >= 4` residents on top of the dye; `:67737-67740`: the
    /// Zoologist opens at `CompletionPercent >= 0.1f`.
    #[test]
    fn the_dye_trader_wants_four_residents_and_the_zoologist_the_bestiary() {
        let world = World::new("t".into(), 50, 50);
        let inv = [slot(1109, 1)];
        let mut state = ArrivalState::new();
        let mut c = ctx(&world, &inv);
        c.residents = 3;
        state.check_for_spawns = 7199;
        update_time_spawn_town_npcs(&mut state, &c, &[]);
        assert!(!state.can_spawn(NpcKind::DyeTrader), "three residents wait");
        c.residents = 4;
        state.check_for_spawns = 7199;
        update_time_spawn_town_npcs(&mut state, &c, &[]);
        assert!(state.can_spawn(NpcKind::DyeTrader), "the fourth opens it");
        // c2371 — `Main.cs:67701` `if (flag4 && num16 < 1 && num40 >= 4)` and
        // the ladder `:67871` `((num42 == 0 && num40 >= 4) & flag4)`: the
        // `unlockedDyeTraderSpawn` unlock does NOT bypass the 4 residents.
        let mut unlocked_world = World::new("t".into(), 50, 50);
        unlocked_world.unlocked_dye_trader_spawn = true;
        let mut c = ctx(&unlocked_world, &[]);
        c.residents = 3;
        state.check_for_spawns = 7199;
        update_time_spawn_town_npcs(&mut state, &c, &[]);
        assert!(
            !state.can_spawn(NpcKind::DyeTrader),
            "unlocked still waits for four residents"
        );
        c.residents = 4;
        state.check_for_spawns = 7199;
        update_time_spawn_town_npcs(&mut state, &c, &[]);
        assert!(
            state.can_spawn(NpcKind::DyeTrader),
            "unlocked opens at the fourth resident"
        );
        // The Zoologist: below 10% closed, at 10% open (the f32 compare).
        assert!(!state.can_spawn(NpcKind::Zoologist));
        c.bestiary_completion = 0.1;
        state.check_for_spawns = 7199;
        update_time_spawn_town_npcs(&mut state, &c, &[]);
        assert!(state.can_spawn(NpcKind::Zoologist), "10% bestiary opens her");
    }

    /// W4-d119 seal (the f41e census × f43 compose) — `Main.cs:67636-67640`:
    /// flag8 = GenuineParty || unlockedSlimeGreenSpawn, the four-row truth
    /// table; `:67757-67760`/`:67919-67922`: the 678 arm also needs num32 < 1.
    /// ZERO draws — the gate never touches the party Next(40) slot.
    #[test]
    fn the_slime_green_flag8_gate_is_party_or_unlock_and_no_resident() {
        // The flag8 truth table (`:67636-67640`).
        assert!(!slime_green_flag8(false, false));
        assert!(slime_green_flag8(true, false), "a genuine party opens it");
        assert!(slime_green_flag8(false, true), "the unlock forces it true");
        assert!(slime_green_flag8(true, true));
        let world = World::new("t".into(), 50, 50);
        let mut c = ctx(&world, &[]);
        // No party, no unlock: closed even with zero residents.
        assert!(!slime_green_can_spawn(&c, false, 0));
        c.genuine_party = true;
        assert!(slime_green_can_spawn(&c, false, 0));
        // A resident Green slime closes it (`num32 < 1`).
        assert!(!slime_green_can_spawn(&c, false, 1));
        // The unlock term works without a party.
        c.genuine_party = false;
        assert!(slime_green_can_spawn(&c, true, 0));
    }

    /// The flag8 gate rides the SAME rate-aware check boundary as the party
    /// Next(40) roll and draws NOTHING itself: the ctx field is a read, not a
    /// roll — a check with genuine_party true only flips the TownSlimeGreen
    /// 678 canSpawn seat (the kind is in LADDER and `condition_holds` reads
    /// `ctx.genuine_party`), leaving the ladder winner (the Guide) and the
    /// PartyGirl flag7 gate untouched.
    #[test]
    fn the_flag8_feed_changes_no_landed_ladder_arm() {
        let world = World::new("t".into(), 50, 50);
        let inv = [slot(71, 5000)];
        let npcs = Vec::new();
        let mut a = ArrivalState::new();
        let mut b = ArrivalState::new();
        let mut ca = ctx(&world, &inv);
        ca.genuine_party = false;
        let mut cb = ctx(&world, &inv);
        cb.genuine_party = true;
        a.check_for_spawns = 7199;
        b.check_for_spawns = 7199;
        let ra = update_time_spawn_town_npcs(&mut a, &ca, &npcs);
        let rb = update_time_spawn_town_npcs(&mut b, &cb, &npcs);
        assert_eq!(ra, rb, "the same ladder winner");
        assert!(!a.can_spawn(NpcKind::TownSlimeGreen));
        assert!(b.can_spawn(NpcKind::TownSlimeGreen), "flag8 opens 678");
        assert_eq!(
            a.can_spawn
                .iter()
                .zip(b.can_spawn.iter())
                .filter(|(x, y)| x != y)
                .count(),
            1,
            "only the 678 canSpawn seat flips on the genuine_party feed"
        );
        assert!(!a.can_spawn(NpcKind::PartyGirl), "flag7 stays its own gate");
        // But the 678 predicate itself flips on the feed.
        assert!(!slime_green_can_spawn(&ca, false, 0));
        assert!(slime_green_can_spawn(&cb, false, 0));
    }

    /// a05-S05-093-1 — `Main.cs:67657-67660`: `(infectedSeed || downedBoss1
    /// || downedBoss2 || downedBoss3) && num4 < 1` opens the Dryad's canSpawn
    /// arm; `:67798-67802`: the infected-seed seat parks her BEFORE the
    /// ladder (ahead of the Guide's seat at `:67807-67810`). ZERO draws.
    #[test]
    fn the_infected_seed_opens_the_dryad_before_the_guide() {
        let mut world = World::new("t".into(), 50, 50);
        world
            .micro_seeds
            .insert(tr_core::seeds::MicroSeedFlags::WORLD_IS_INFECTED);
        let inv: [ItemSlot; 0] = [];
        assert!(condition_holds(NpcKind::Dryad, &ctx(&world, &inv)));
        let mut state = ArrivalState::new();
        state.check_for_spawns = 7199;
        assert_eq!(
            update_time_spawn_town_npcs(&mut state, &ctx(&world, &inv), &[]),
            Some(NpcKind::Dryad),
            "the infected seat outranks the Guide's arm"
        );
        // `num4 < 1`: a resident Dryad closes the seat and the Guide leads.
        let mut dryad = Npc::new(NpcKind::Dryad, 0.0, 0.0, 1, 0.0);
        dryad.hp = dryad.max_hp;
        state.check_for_spawns = 7199;
        assert_eq!(
            update_time_spawn_town_npcs(&mut state, &ctx(&world, &inv), &[dryad]),
            Some(NpcKind::Guide)
        );
        // Without the seed (and no boss) the Dryad stays closed.
        let plain = World::new("t".into(), 50, 50);
        assert!(!condition_holds(NpcKind::Dryad, &ctx(&plain, &inv)));
    }

    /// a05-S05-093-2 — `Main.cs:67737-67740`: the Zoologist's canSpawn arm is
    /// `(vampireSeed && !infectedSeed) || bestiary >= 0.1`; `:67803-67806`:
    /// the vampire seat parks him after the Dryad's seat and ahead of the
    /// Guide's. ZERO draws (both terms are pure reads).
    #[test]
    fn the_vampire_seed_opens_the_zoologist_before_the_guide() {
        let mut world = World::new("t".into(), 50, 50);
        let inv: [ItemSlot; 0] = [];
        // A classic world: no bestiary progress, no vampire seed — closed.
        assert!(!condition_holds(NpcKind::Zoologist, &ctx(&world, &inv)));
        // The vampire seed opens the canSpawn arm.
        world
            .micro_seeds
            .insert(tr_core::seeds::MicroSeedFlags::VAMPIRISM);
        assert!(condition_holds(NpcKind::Zoologist, &ctx(&world, &inv)));
        // And the pre-ladder seat wins the check ahead of the Guide's arm.
        let mut state = ArrivalState::new();
        state.check_for_spawns = 7199;
        assert_eq!(
            update_time_spawn_town_npcs(&mut state, &ctx(&world, &inv), &[]),
            Some(NpcKind::Zoologist),
            "the vampire seat outranks the Guide's arm"
        );
        // `num27 < 1`: a resident Zoologist closes the seat and the Guide leads.
        let mut zoo = Npc::new(NpcKind::Zoologist, 0.0, 0.0, 1, 0.0);
        zoo.hp = zoo.max_hp;
        state.check_for_spawns = 7199;
        assert_eq!(
            update_time_spawn_town_npcs(&mut state, &ctx(&world, &inv), &[zoo]),
            Some(NpcKind::Guide)
        );
        // `!infectedSeed` cancels the vampire term...
        let mut infected = World::new("t".into(), 50, 50);
        infected
            .micro_seeds
            .insert(tr_core::seeds::MicroSeedFlags::VAMPIRISM);
        infected
            .micro_seeds
            .insert(tr_core::seeds::MicroSeedFlags::WORLD_IS_INFECTED);
        assert!(!condition_holds(NpcKind::Zoologist, &ctx(&infected, &inv)));
        // ...while the bestiary term alone still opens the canSpawn arm
        // (the ladder arm `:67903-67906`).
        let mut bestiary = ctx(&infected, &inv);
        bestiary.bestiary_completion = 0.1;
        assert!(condition_holds(NpcKind::Zoologist, &bestiary));
    }
}
