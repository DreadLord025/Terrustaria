//! The NetModule system: the `82` envelope registry and the ported module
//! bodies.
//!
//! The envelope is `[u16 length][u8 82][u16 moduleId][module body]`
//! (`Terraria/Net/NetPacket.cs:19-42`), dispatched by `NetManager.Read`
//! (`NetManager.cs:48-64`) to the module registered under that id. The ids
//! are sequential in registration order — `NetworkInitializer.cs:11-25` — so
//! the numbering below is fixed even for the modules the port does not carry
//! yet.
//!
//! The ported set for M6-NET-4: Text (chat), Ping (the world-map marker
//! relay, `NetPingModule`), Ambience (sky-entity spawn relay) and Particles
//! (the spawn relay, no particle system in the port yet). Modules 11-14 (banners, crafting
//! requests, leashed entities, unbreakable-wall scan) carry their bodies and
//! apply to the port stores (R-L7-5). The remaining ids ride reserved with
//! citations — their bodies land with the systems' multiplayer passes.

use std::time::Instant;

use glam::Vec2;
use tr_core::TILE_PX;

use crate::ambience::{self, AmbienceCtx, SkyEntityType};
use crate::app::{App, NetRole};
use crate::creative::{PowerId, PowerState};
use crate::net::{self, C2s, S2c};
use crate::player;

/// The module ids in the C#'s registration order
/// (`Terraria/Initializers/NetworkInitializer.cs:11-25`). The unmapped ones
/// are reserved: 0 NetLiquid (the batched liquid sync — the port's clients
/// simulate liquids locally, M6-NET-5), 5/7 NetCreativeUnlocks (+Report) and
/// 6/10 NetCreativePowers (+Permissions) — the creative registry's
/// per-player split is the M6-CREATIVE follow-up. Module 8 NetTeleportPylon
/// is the request/response pair: a client sends `PlayerRequestsTeleport`
/// (sub 2) and the host answers with the kind-0 `65 TeleportEntity`
/// broadcast or a targeted refusal (`host_module`'s `TELEPORT_PYLON` arm,
/// A08-0004; `client_module` only well-formed-checks the `[sub][x][y][type]`
/// body — the client pylon list is scanned from the replicated tile
/// entities). Module 4 NetBestiary is implemented client-side
/// (`client_module`'s `BESTIARY` arm, sent from `netglue.rs`).
pub mod module_id {
    pub const LIQUID: u16 = 0; // NetLiquidModule.cs
    pub const TEXT: u16 = 1; // NetTextModule.cs
    pub const PING: u16 = 2; // NetPingModule.cs
    pub const AMBIENCE: u16 = 3; // NetAmbienceModule.cs
    pub const BESTIARY: u16 = 4; // NetBestiaryModule.cs
    pub const CREATIVE_UNLOCKS: u16 = 5; // NetCreativeUnlocksModule.cs
    pub const CREATIVE_POWERS: u16 = 6; // NetCreativePowersModule.cs
    pub const CREATIVE_UNLOCKS_REPORT: u16 = 7; // NetCreativeUnlocksPlayerReportModule.cs
    pub const TELEPORT_PYLON: u16 = 8; // NetTeleportPylonModule.cs
    pub const PARTICLES: u16 = 9; // NetParticlesModule.cs
    pub const CREATIVE_PERMISSIONS: u16 = 10; // NetCreativePowerPermissionsModule.cs
    /// `BannerSystem.NetBannersModule` (`BannerSystem.cs:13`, registered
    /// `NetworkInitializer.cs:22`). L7-10.
    pub const BANNERS: u16 = 11;
    /// `CraftingRequests.NetCraftingRequestsModule` (`CraftingRequests.cs:25`,
    /// registered `:23`). L7-10.
    pub const CRAFTING_REQUESTS: u16 = 12;
    /// `LeashedEntity.NetModule` (`LeashedEntity.cs:14`, registered `:24`).
    /// L7-10.
    pub const LEASHED_ENTITY: u16 = 13;
    /// `UnbreakableWallScan.NetModule` (`UnbreakableWallScan.cs:9`, registered
    /// `:25`). L7-10.
    pub const UNBREAKABLE_WALL: u16 = 14;
}

/// One leashed entity mirrored from `LeashedEntity.NetModule` (module 13):
/// the slot, the registry kind, the anchor and the raw `NetSend` payload.
/// The port has no kite/leash simulation, so the decoded state lives here
/// (R-L7-5).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LeashedEntity {
    pub kind: u32,
    pub anchor_x: i16,
    pub anchor_y: i16,
    pub payload: Vec<u8>,
}

/// The port-side stores for the semantic halves of modules 11-14 (R-L7-5).
#[derive(Clone, Debug, Default)]
pub struct NetStores {
    /// `LeashedEntity`'s slot registry (module 13).
    pub leashed: std::collections::HashMap<u32, LeashedEntity>,
    /// `UnbreakableWallScan.NetModule` (14): the per-player `inside`
    /// unbreakable-wall latch the scan publishes.
    pub unbreakable_walls: std::collections::HashMap<u8, bool>,
}

/// `SkyEntityType`'s wire byte — the C# `SkyEntityType.cs` declaration order
/// (verified identical 0..18).
pub fn sky_entity_type_byte(ty: SkyEntityType) -> u8 {
    match ty {
        SkyEntityType::BirdsV => 0,
        SkyEntityType::Wyvern => 1,
        SkyEntityType::Airship => 2,
        SkyEntityType::AirBalloon => 3,
        SkyEntityType::Eyeball => 4,
        SkyEntityType::Meteor => 5,
        SkyEntityType::BoneSerpent => 6,
        SkyEntityType::Bats => 7,
        SkyEntityType::Butterflies => 8,
        SkyEntityType::LostKite => 9,
        SkyEntityType::Vulture => 10,
        SkyEntityType::PixiePosse => 11,
        SkyEntityType::Seagulls => 12,
        SkyEntityType::SlimeBalloons => 13,
        SkyEntityType::Gastropods => 14,
        SkyEntityType::Pegasus => 15,
        SkyEntityType::EaterOfSouls => 16,
        SkyEntityType::Crimera => 17,
        SkyEntityType::Hellbats => 18,
    }
}

/// The `SkyKind` → `SkyEntityType` mapping for the relay.
///
/// The `SkyKind` variants are the port's rendering names, so this match MUST
/// name the real variants: a bare identifier that is not a variant (the old
/// `Hellbats`/`Eyeball`/`EaterOfSouls`/`Crimera` arms versus `HellBat` /
/// `Eoc(EocVariant)`) is a catch-all binding and makes every later arm
/// unreachable — which relayed `HellBat`, the `Eoc` family, `Meteor`,
/// `BoneSerpent`, `Airship`, `AirBalloon` and `Wyvern` as `Hellbats`.
fn sky_kind_to_type(k: crate::ambience::SkyKind) -> SkyEntityType {
    use crate::ambience::EocVariant;
    use crate::ambience::SkyKind::*;
    match k {
        Butterflies => SkyEntityType::Butterflies,
        LostKite => SkyEntityType::LostKite,
        Pegasus => SkyEntityType::Pegasus,
        Vulture => SkyEntityType::Vulture,
        PixiePosse => SkyEntityType::PixiePosse,
        BirdsPack => SkyEntityType::BirdsV,
        Seagulls => SkyEntityType::Seagulls,
        Gastropod => SkyEntityType::Gastropods,
        SlimeBalloons => SkyEntityType::SlimeBalloons,
        Bats => SkyEntityType::Bats,
        HellBat => SkyEntityType::Hellbats,
        Eoc(EocVariant::Eyeball) => SkyEntityType::Eyeball,
        Eoc(EocVariant::Eos) => SkyEntityType::EaterOfSouls,
        Eoc(EocVariant::Crimera) => SkyEntityType::Crimera,
        Meteor => SkyEntityType::Meteor,
        BoneSerpent => SkyEntityType::BoneSerpent,
        Airship => SkyEntityType::Airship,
        AirBalloon => SkyEntityType::AirBalloon,
        Wyvern => SkyEntityType::Wyvern,
    }
}

pub fn sky_entity_type_from_byte(v: u8) -> Option<SkyEntityType> {
    Some(match v {
        0 => SkyEntityType::BirdsV,
        1 => SkyEntityType::Wyvern,
        2 => SkyEntityType::Airship,
        3 => SkyEntityType::AirBalloon,
        4 => SkyEntityType::Eyeball,
        5 => SkyEntityType::Meteor,
        6 => SkyEntityType::BoneSerpent,
        7 => SkyEntityType::Bats,
        8 => SkyEntityType::Butterflies,
        9 => SkyEntityType::LostKite,
        10 => SkyEntityType::Vulture,
        11 => SkyEntityType::PixiePosse,
        12 => SkyEntityType::Seagulls,
        13 => SkyEntityType::SlimeBalloons,
        14 => SkyEntityType::Gastropods,
        15 => SkyEntityType::Pegasus,
        16 => SkyEntityType::EaterOfSouls,
        17 => SkyEntityType::Crimera,
        18 => SkyEntityType::Hellbats,
        _ => return None,
    })
}

// ---------------------------------------------------------------------------
// Module bodies
// ---------------------------------------------------------------------------

/// `NetTextModule`'s client→server body (`ChatMessage.cs:29-37`): the
/// command id (the `ChatCommandAttribute` name, e.g. `"Say"`/`"Party"`) and
/// the command's remainder.
#[derive(Clone, Debug, PartialEq)]
pub struct ChatMessage {
    pub command: String,
    pub text: String,
}

impl ChatMessage {
    pub fn write_to(&self, w: net::NetWriter) -> net::NetWriter {
        w.str(&self.command).str(&self.text)
    }
    pub fn read_from(r: &mut net::NetReader) -> Option<Self> {
        Some(Self {
            command: r.str()?,
            text: r.str()?,
        })
    }
}

/// `NetTextModule`'s server→client body (`NetTextModule.cs:24-37`): the
/// author's slot (255 = the server), the `NetworkText` (mode + text + the
/// keyed/format substitution list) and the RGB. The text is resolved on read
/// like `NetworkText.Deserialize` → `ChatHelper.DisplayMessage` (`ChatHelper.cs:83`,
/// `text2 = text.ToString()`), so a `LocalizationKey`/`Formattable` body shows
/// its resolved string, never the raw key/template (AUDIT a18-012).
#[derive(Clone, Debug, PartialEq)]
pub struct ServerMessage {
    pub author: u8,
    pub text: String,
    pub color: net::Rgb,
}

impl ServerMessage {
    pub fn write_to(&self, w: net::NetWriter) -> net::NetWriter {
        w.u8(self.author)
            .u8(0) // the literal NetworkText mode
            .str(&self.text)
            .rgb(self.color)
    }
    /// `NetTextModule.SerializeServerMessage` with a `NetworkText.FromKey`
    /// (`LocalizedText.ToNetworkText` → `NetworkText.FromKey(Key)`): mode 2
    /// (`LocalizationKey`), the key, zero substitutions and the RGB
    /// (`NetworkText.cs:65-70`), so each receiving client resolves the key in
    /// its own culture. Only the literal path goes through `write_to`.
    pub fn keyed_body(author: u8, key: &str, color: net::Rgb) -> Vec<u8> {
        module_body(
            net::NetWriter::open(0)
                .u8(author)
                .u8(2) // `Mode.LocalizationKey`
                .str(key)
                .u8(0) // zero substitutions (`SerializeSubstitutionList`)
                .rgb(color),
        )
    }
    /// `NetTextModule.SerializeServerMessage` (`NetTextModule.cs:24-31`) for
    /// the command's actual `NetworkText`: the author byte,
    /// `text.Serialize(writer)` (`NetworkText.cs:65-82`: mode + text + the
    /// substitution list for modes 1/2) and the RGB.
    pub fn net_text_body(author: u8, text: &crate::chat::WireText, color: net::Rgb) -> Vec<u8> {
        module_body(text.write_to(net::NetWriter::open(0).u8(author)).rgb(color))
    }
    pub fn read_from(r: &mut net::NetReader) -> Option<Self> {
        Self::read_from_with(r, false)
    }
    /// `NetTextModule.DeserializeAsClient` (`NetTextModule.cs:33-40`) →
    /// `ChatHelper.DisplayMessage` → `NetworkText.ToString()` with the local
    /// `Main.HidePassword` mask (`NetworkText.cs:146-165`, A09-0148): a
    /// `Crossplay.UPNPMessage` body masks its literal substitutions when
    /// `hide_password` is on.
    pub fn read_from_with(r: &mut net::NetReader, hide_password: bool) -> Option<Self> {
        let author = r.u8()?;
        // `NetTextModule.cs:36`: `NetworkText.Deserialize(reader)` — the
        // resolved text (`NetworkText.cs:132-177`), then the RGB (`:37`).
        let text = net::NetText::read_from(r)?.resolve_with(hide_password);
        let color = r.rgb()?;
        Some(Self {
            author,
            text,
            color,
        })
    }
}

/// `NetPingModule`'s body (`NetPingModule.cs:9-14`): the invoking player's
/// position.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ping {
    pub x: f32,
    pub y: f32,
}

impl Ping {
    pub fn write_to(&self, w: net::NetWriter) -> net::NetWriter {
        w.f32(self.x).f32(self.y)
    }
    pub fn read_from(r: &mut net::NetReader) -> Option<Self> {
        Some(Self {
            x: r.f32()?,
            y: r.f32()?,
        })
    }
}

/// `NetAmbienceModule`'s body (`NetAmbienceModule.cs:11-19`): the invoking
/// player, the spawn seed and the sky-entity type. No position — the
/// receiving side derives it from the seed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AmbienceSpawn {
    pub player: u8,
    pub seed: i32,
    pub kind: u8,
}

impl AmbienceSpawn {
    pub fn write_to(&self, w: net::NetWriter) -> net::NetWriter {
        w.u8(self.player).i32(self.seed).u8(self.kind)
    }
    pub fn read_from(r: &mut net::NetReader) -> Option<Self> {
        Some(Self {
            player: r.u8()?,
            seed: r.i32()?,
            kind: r.u8()?,
        })
    }
}

/// `NetParticlesModule`'s body (`NetParticlesModule.cs:9-15` +
/// `ParticleOrchestraSettings.cs:16-29`): the type, the world position, the
/// movement vector, the per-type info piece and the invoking player.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Particles {
    pub kind: u8,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub info: i32,
    pub invoker: u8,
}

impl Particles {
    pub fn write_to(&self, w: net::NetWriter) -> net::NetWriter {
        w.u8(self.kind)
            .f32(self.x)
            .f32(self.y)
            .f32(self.vx)
            .f32(self.vy)
            .i32(self.info)
            .u8(self.invoker)
    }
    pub fn read_from(r: &mut net::NetReader) -> Option<Self> {
        Some(Self {
            kind: r.u8()?,
            x: r.f32()?,
            y: r.f32()?,
            vx: r.f32()?,
            vy: r.f32()?,
            info: r.i32()?,
            invoker: r.u8()?,
        })
    }
}

// ---------------------------------------------------------------------------
// Bestiary (module 4)
// ---------------------------------------------------------------------------

/// `NetBestiaryModule`'s body (`NetBestiaryModule.cs:7-74`). The C# carries
/// three unlock kinds (`BestiaryUnlockType`, `:9-14`); the port now decodes
/// all three — `Kill` (`:49-56`), `Chat` (`:57-63`) and `Sight` (`:64-70`) —
/// and `App::client_module` applies them to the `kills`/`chats`/`sights`
/// trackers (`tr_core::bestiary`, a14-m01-4).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BestiaryKill {
    /// `BestiaryUnlockType` (`NetBestiaryModule.cs:9-14`): 0 Kill, 1 Sight,
    /// 2 Chat — the body's leading tag byte.
    pub kind: u8,
    /// The NPC's net id (`(short)npcNetId`, `:20`/`:29`/`:37`).
    pub npc_net_id: i16,
    /// `Write7BitEncodedInt(killcount)` (`:21`) — the Kill arm only; 0 for
    /// the Sight/Chat bodies (`:28-30`/`:37-39`).
    pub kill_count: u32,
}

impl BestiaryKill {
    /// `NetBestiaryModule.SerializeKillCount` (`:16-23`).
    pub fn new(npc_net_id: i16, kill_count: i32) -> Self {
        Self {
            kind: 0,
            npc_net_id,
            kill_count: kill_count.max(0) as u32,
        }
    }
    /// `SerializeKillCount` (`:16-23`) writes the 7-bit count; the
    /// `SerializeSight`/`SerializeChat` writers (`:25-39`) stop after the
    /// kind byte + net id (AUDIT a18-189).
    pub fn write_to(&self, w: net::NetWriter) -> net::NetWriter {
        let w = w.u8(self.kind).i16(self.npc_net_id);
        if self.kind == 0 {
            w.u7(self.kill_count)
        } else {
            w
        }
    }
    /// `Deserialize`'s three arms (`:47-71`): every kind reads the tag byte
    /// then the net id; only Kill carries the 7-bit count.
    pub fn read_from(r: &mut net::NetReader) -> Option<Self> {
        let kind = r.u8()?;
        if kind > 2 {
            return None;
        }
        let npc_net_id = r.i16()?;
        let kill_count = if kind == 0 { r.u7()? } else { 0 };
        Some(Self {
            kind,
            npc_net_id,
            kill_count,
        })
    }
}

// ---------------------------------------------------------------------------
// Banners (module 11) — `BannerSystem.NetBannersModule` (`BannerSystem.cs:13-122`)
// ---------------------------------------------------------------------------

/// The five `MessageType` arms (`BannerSystem.cs:15-22`). The bodies are
/// decoded here and applied by `App::client_module`/`host_module` to the
/// `App.banners` store (R-L7-5).
#[derive(Clone, Debug, PartialEq)]
pub enum BannerMessage {
    /// `WriteFullState` (`:24-30`): `BannerSystem.Save` — a short count +
    /// `(int)` kill counts, then a short count + `(ushort)` claimable counts.
    FullState {
        kill_counts: Vec<i32>,
        claimable: Vec<u16>,
    },
    /// `WriteKillCountUpdate` (`:32-39`): `(short)` banner + `(int)` count.
    KillCount { banner: i16, count: i32 },
    /// `WriteClaimCountUpdate` (`:41-48`): `(short)` banner + `(ushort)` count.
    ClaimCount { banner: i16, count: u16 },
    /// `WriteClaimRequest` (`:50-57`): `(short)` banner + `(ushort)` amount.
    ClaimRequest { banner: i16, amount: u16 },
    /// `WriteClaimResponse` (`:59-67`): `(short)` banner + `(ushort)` amount +
    /// the granted bool.
    ClaimResponse {
        banner: i16,
        amount: u16,
        granted: bool,
    },
}

impl BannerMessage {
    pub fn write_to(&self, w: net::NetWriter) -> net::NetWriter {
        match self {
            Self::FullState {
                kill_counts,
                claimable,
            } => {
                let mut w = w.u8(0).i16(kill_counts.len() as i16);
                for v in kill_counts {
                    w = w.i32(*v);
                }
                w = w.i16(claimable.len() as i16);
                for v in claimable {
                    w = w.u16(*v);
                }
                w
            }
            Self::KillCount { banner, count } => w.u8(1).i16(*banner).i32(*count),
            Self::ClaimCount { banner, count } => w.u8(2).i16(*banner).u16(*count),
            Self::ClaimRequest { banner, amount } => w.u8(3).i16(*banner).u16(*amount),
            Self::ClaimResponse {
                banner,
                amount,
                granted,
            } => w
                .u8(4)
                .i16(*banner)
                .u16(*amount)
                .u8(u8::from(*granted)),
        }
    }

    pub fn read_from(r: &mut net::NetReader) -> Option<Self> {
        Some(match r.u8()? {
            0 => {
                let n = r.i16()?.max(0);
                // A09-0178: each kill count is 4 bytes on the wire — clamp the
                // pre-allocation to the actual body (C# reads without new List(n)).
                let mut kill_counts = Vec::with_capacity((n as usize).min(r.remaining() / 4));
                for _ in 0..n {
                    kill_counts.push(r.i32()?);
                }
                let n = r.i16()?.max(0);
                // A09-0178: each claimable banner id is 2 bytes on the wire.
                let mut claimable = Vec::with_capacity((n as usize).min(r.remaining() / 2));
                for _ in 0..n {
                    claimable.push(r.u16()?);
                }
                Self::FullState {
                    kill_counts,
                    claimable,
                }
            }
            1 => Self::KillCount {
                banner: r.i16()?,
                count: r.i32()?,
            },
            2 => Self::ClaimCount {
                banner: r.i16()?,
                count: r.u16()?,
            },
            3 => Self::ClaimRequest {
                banner: r.i16()?,
                amount: r.u16()?,
            },
            4 => Self::ClaimResponse {
                banner: r.i16()?,
                amount: r.u16()?,
                granted: r.bool()?,
            },
            _ => return None,
        })
    }
}

// ---------------------------------------------------------------------------
// Crafting requests (module 12) — `CraftingRequests.cs:25-86`
// ---------------------------------------------------------------------------

/// `WriteRequest` (`CraftingRequests.cs:27-42`): a 7-bit item count of
/// `(int) itemIdOrRecipeGroup + 7-bit stack`, then a 7-bit chest count of
/// 7-bit chest indices.
#[derive(Clone, Debug, PartialEq)]
pub struct CraftingRequest {
    pub items: Vec<(i32, u32)>,
    pub chests: Vec<i32>,
}

impl CraftingRequest {
    pub fn write_to(&self, w: net::NetWriter) -> net::NetWriter {
        let mut w = w.u7(self.items.len() as u32);
        for (id, stack) in &self.items {
            w = w.i32(*id).u7(*stack);
        }
        w = w.u7(self.chests.len() as u32);
        for c in &self.chests {
            w = w.u7(*c as u32);
        }
        w
    }

    /// `DeserializeRequest` (`:51-67`). The wire counts come straight from an
    /// untrusted 7-bit int (up to `0xFFFFFFFF`), so never pre-allocate from
    /// them: each item needs at least 5 body bytes (i32 + 1-byte u7) and each
    /// chest at least 1 byte, and the body is bounded by the packet size. C#
    /// `new List<T>(num)` throws a catchable ArgumentOutOfRange/OutOfMemory
    /// (dropped per packet); a raw count here would abort the host.
    pub fn read_from(r: &mut net::NetReader) -> Option<Self> {
        let n = r.u7()?;
        let mut items = Vec::with_capacity((n as usize).min(r.remaining() / 5));
        for _ in 0..n {
            items.push((r.i32()?, r.u7()?));
        }
        let n = r.u7()?;
        let mut chests = Vec::with_capacity((n as usize).min(r.remaining()));
        for _ in 0..n {
            chests.push(r.u7()? as i32);
        }
        Some(Self { items, chests })
    }
}

/// `WriteResponse` (`:44-49`): one bool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CraftingResponse(pub bool);

impl CraftingResponse {
    pub fn write_to(self, w: net::NetWriter) -> net::NetWriter {
        w.u8(u8::from(self.0))
    }
    pub fn read_from(r: &mut net::NetReader) -> Option<Self> {
        Some(Self(r.bool()?))
    }
}

// ---------------------------------------------------------------------------
// Leashed entities (module 13) — `LeashedEntity.cs:14-112`
// ---------------------------------------------------------------------------

/// The three `MessageType` arms (`LeashedEntity.cs:16-22`). The entity
/// payload is registry-specific (`NetSend`); without the port's leashed
/// registry it rides as opaque trailing bytes.
#[derive(Clone, Debug, PartialEq)]
pub enum LeashedMessage {
    /// `Remove` (`:33-35`, writer `:48-54`): `7-bit` slot.
    Remove { slot: u32 },
    /// `FullSync` (`:36-38`, writer `:56-74`): slot, type, `Point16` anchor,
    /// then the entity's `NetSend` payload.
    FullSync {
        slot: u32,
        kind: u32,
        anchor_x: i16,
        anchor_y: i16,
        payload: Vec<u8>,
    },
    /// `PartialSync` (`:39-41`): slot, type, then the payload.
    PartialSync {
        slot: u32,
        kind: u32,
        payload: Vec<u8>,
    },
}

impl LeashedMessage {
    pub fn write_to(&self, w: net::NetWriter) -> net::NetWriter {
        match self {
            Self::Remove { slot } => w.u8(0).u7(*slot),
            Self::FullSync {
                slot,
                kind,
                anchor_x,
                anchor_y,
                payload,
            } => w
                .u8(1)
                .u7(*slot)
                .u7(*kind)
                .i16(*anchor_x)
                .i16(*anchor_y)
                .raw(payload),
            Self::PartialSync {
                slot,
                kind,
                payload,
            } => w.u8(2).u7(*slot).u7(*kind).raw(payload),
        }
    }

    pub fn read_from(r: &mut net::NetReader) -> Option<Self> {
        Some(match r.u8()? {
            0 => Self::Remove { slot: r.u7()? },
            1 => Self::FullSync {
                slot: r.u7()?,
                kind: r.u7()?,
                anchor_x: r.i16()?,
                anchor_y: r.i16()?,
                payload: r.rest()?.to_vec(),
            },
            2 => Self::PartialSync {
                slot: r.u7()?,
                kind: r.u7()?,
                payload: r.rest()?.to_vec(),
            },
            _ => return None,
        })
    }
}

// ---------------------------------------------------------------------------
// Unbreakable-wall scan (module 14) — `UnbreakableWallScan.cs:9-28`
// ---------------------------------------------------------------------------

/// `(byte) player, bool insideUnbreakableWalls` (`UnbreakableWallScan.cs:17`,
/// writer `:24-25`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnbreakableWall {
    pub player: u8,
    pub inside: bool,
}

impl UnbreakableWall {
    pub fn write_to(self, w: net::NetWriter) -> net::NetWriter {
        w.u8(self.player).u8(u8::from(self.inside))
    }
    pub fn read_from(r: &mut net::NetReader) -> Option<Self> {
        Some(Self {
            player: r.u8()?,
            inside: r.bool()?,
        })
    }
}

// ---------------------------------------------------------------------------
// Dispatch
// ---------------------------------------------------------------------------

/// The registered command ids handled by the generic arm
/// (`ChatInitializer.cs:19-28`): `Say` is the default command
/// (`AddDefaultCommand<SayChatCommand>`) and `Party` has its own team
/// fan-out arm. A wire id outside this set falls back to `Say`
/// (`ChatCommandProcessor.cs:99-111`).
const REGISTERED_COMMANDS: [&str; 11] = [
    "Roll",
    "Emote",
    "Playing",
    "RPS",
    "Emoji",
    "Help",
    "Death",
    "PVPDeath",
    "AllDeath",
    "AllPVPDeath",
    "BossDamage",
];

/// A09-0152 — the `Main.player` slot table the invoker-indexed particle
/// orchestras resolve against (`ParticleOrchestrator.cs:420`/`:439`/`:456`/
/// `:915-918`/`:1927`/`:2381-2382`/`:2875`): the local player at `local_id`,
/// each synced peer snapshot at its net slot (rebuilt as a `Player` via
/// `remote_draw_player` with the synced position/hitbox, no draw netOffset).
/// Only the seven kinds that actually read `players` pay for the rebuild.
fn with_particle_players<R>(
    local_id: u32,
    local: Option<&crate::player::Player>,
    remotes: &std::collections::HashMap<u32, net::PlayerNet>,
    world: &tr_core::World,
    kind: u8,
    f: impl FnOnce(&[Option<&crate::player::Player>]) -> R,
) -> R {
    use crate::orch_dispatch::d54_kind;
    use crate::orchestrator_dust::orchestra_kind;
    let reads_players = matches!(
        kind,
        orchestra_kind::DEAD_CELLS_BEHEADED_EFFECT
            | orchestra_kind::PLAYER_VOICE_OVERRIDE_SOUND
            | d54_kind::ARMLET_OF_RUIN_RECHARGE
            | d54_kind::PYROCLASTIC_STONE_RECHARGE
            | d54_kind::SNAPPING_STONE_RECHARGE
            | d54_kind::PALADINS_SHIELD_HIT
            | d54_kind::LOADOUT_CHANGE
    );
    let mut owned: Vec<(usize, crate::player::Player)> = Vec::new();
    if reads_players {
        for (&id, rp) in remotes {
            let slot = id as usize;
            if slot >= 256 || id == local_id {
                continue;
            }
            let (mut pl, _, _) = crate::render::tiles::remote_draw_player(rp, world);
            let (_, _, w, h) = rp.hitbox();
            pl.x = rp.x;
            pl.y = rp.y;
            pl.vx = rp.vx;
            pl.vy = rp.vy;
            pl.width = w as f32;
            pl.height = h as f32;
            owned.push((slot, pl));
        }
    }
    let mut table: Vec<Option<&crate::player::Player>> = vec![None; 256];
    for (slot, pl) in &owned {
        table[*slot] = Some(pl);
    }
    if let Some(lp) = local {
        if let Some(cell) = table.get_mut(local_id as usize) {
            *cell = Some(lp);
        }
    }
    f(&table)
}

/// A09-0208 — `App::net_send_particle` against the bare `NetRole` (callers
/// holding disjoint `App` field borrows, e.g. `loot_rng = app.rngs.stream(..)`
/// or the item pass's `world`/`items` borrows, cannot borrow the whole `App`).
/// Same routing as `App::send_module`: Client → `C2s::NetModule`, Host →
/// `S2c::NetModule` broadcast, SP → nothing.
pub(crate) fn net_send_particle_on(
    net: &NetRole,
    kind: u8,
    settings: &crate::orchestrator_dust::OrchestraSettings,
) {
    let body = Particles {
        kind,
        x: settings.position.x,
        y: settings.position.y,
        vx: settings.movement.x,
        vy: settings.movement.y,
        info: settings.info,
        invoker: settings.invoker,
    }
    .encode();
    match net {
        NetRole::Client(client) => client.send(&C2s::NetModule {
            module: module_id::PARTICLES,
            body,
        }),
        NetRole::Host(server) => server.broadcast(&S2c::NetModule {
            module: module_id::PARTICLES,
            body,
        }),
        NetRole::Off => {}
    }
}

impl App {
    /// Sends a module envelope to the host (the client-side send) or, on a
    /// host, to every client (the server's own outgoing module packet, e.g.
    /// `Main.TriggerPing`'s `NetPingModule` relay, `Main.cs:58146-58156`).
    pub(crate) fn send_module(&self, module: u16, body: &[u8]) {
        match &self.net {
            NetRole::Client(client) => client.send(&C2s::NetModule {
                module,
                body: body.to_vec(),
            }),
            NetRole::Host(server) => server.broadcast(&S2c::NetModule {
                module,
                body: body.to_vec(),
            }),
            NetRole::Off => {}
        }
    }

    /// A09-0208 — the network tail of `ParticleOrchestrator.RequestParticleSpawn`
    /// (`clientOnly: false`, `ParticleOrchestrator.cs:52-63`) and of
    /// `BroadcastOrRequestParticleSpawn` (`:79-90`): the local
    /// `SpawnParticlesDirect` already ran at the call site, and the caller now
    /// ships `NetParticlesModule.Serialize(type, settings)` (`NetParticlesModule.cs:
    /// 9-15`): `[u8 type][f32 x][f32 y][f32 vx][f32 vy][i32 info][u8 invoker]`.
    /// A client sends it to the server (`SendToServer`); a Host&Play host
    /// broadcasts it to its clients (`SendToServerOrBroadcast` — the host's own
    /// player already spawned locally); SP sends nothing. `settings.invoker`
    /// must carry the wire invoker (`Main.myPlayer` / the override slot).
    pub(crate) fn net_send_particle(
        &self,
        kind: u8,
        settings: &crate::orchestrator_dust::OrchestraSettings,
    ) {
        net_send_particle_on(&self.net, kind, settings);
    }

    /// A09-0151 — `CreativeUI.SacrificeItem`'s net report (`CreativeUI.cs:308-
    /// 309`): `NetCreativeUnlocksPlayerReportModule.SerializeSacrificeRequest(
    /// Main.myPlayer, item.type, num2)` → `SendToServer(packet)` on a client.
    /// In Host&Play the host process is the server, so its frame rides the same
    /// `Broadcast(..., userId)` to every peer (the host's own tracker already
    /// registered locally).
    pub(crate) fn send_creative_sacrifice_report(&self, item_id: u16, amount: u32) {
        let mut body = vec![self.local_id as u8];
        body.extend_from_slice(&item_id.to_le_bytes());
        body.extend_from_slice(&(amount.min(u16::MAX as u32) as u16).to_le_bytes());
        let module = module_id::CREATIVE_UNLOCKS_REPORT;
        match &self.net {
            NetRole::Client(client) => client.send(&C2s::NetModule { module, body }),
            NetRole::Host(server) => server.broadcast(&S2c::NetModule { module, body }),
            NetRole::Off => {}
        }
    }

    /// C0222 (AUDIT-5) — the `7 WorldInfo` body from the live world.
    /// Mirrors `netglue.rs`'s `world_info` (`NetMessage.cs:226-415`, the same
    /// field order): `host_module` runs while `poll_net` has swapped `self.net`
    /// to `NetRole::Off`, so `net_world_repush` is a no-op during the dispatch
    /// and the creative-time arm broadcasts directly through the passed server.
    /// TODO(cross-file): make `netglue::world_info` `pub(crate)` and drop this
    /// copy so the two writers cannot drift.
    fn host_world_info(&self) -> net::WorldInfo {
        let w = &self.world;
        let mut f = [net::BitsByte::new(); 11];
        f[0].set(0, w.shadow_orb_smashed);
        f[0].set(1, w.downed_eoc);
        f[0].set(2, w.downed_eow);
        f[0].set(3, w.downed_skeletron);
        f[0].set(4, w.hard_mode);
        f[0].set(5, w.downed_clown);
        f[0].set(7, w.downed_plant_boss);
        f[1].set(0, w.downed_mech_boss1);
        f[1].set(1, w.downed_mech_boss2);
        f[1].set(2, w.downed_mech_boss3);
        f[1].set(3, w.downed_mech_boss_any());
        f[1].set(4, self.cloud_field.cloud_bg_active >= 1.0);
        f[1].set(5, w.crimson);
        f[1].set(6, w.pumpkin_moon);
        f[1].set(7, w.snow_moon);
        f[2].set(1, w.fast_forward_to_dawn);
        f[2].set(2, w.slime_rain);
        f[2].set(3, w.downed_slime_king);
        f[2].set(4, w.downed_queen_bee);
        f[2].set(5, w.downed_fishron);
        f[2].set(6, w.downed_martians);
        f[2].set(7, w.downed_ancient_cultist);
        f[3].set(0, w.downed_moon_lord);
        f[3].set(1, w.downed_halloween_king);
        f[3].set(2, w.downed_halloween_tree);
        f[3].set(3, w.downed_christmas_ice_queen);
        f[3].set(4, w.downed_christmas_santank);
        f[3].set(5, w.downed_christmas_tree);
        f[3].set(6, w.downed_golem);
        f[3].set(7, crate::world_events::party_is_up(&self.world_events));
        f[4].set(0, w.downed_pirates);
        f[4].set(1, w.downed_frost);
        f[4].set(2, w.downed_goblins);
        f[4].set(3, self.sandstorm.happening);
        f[4].set(4, w.dd2_event_ongoing);
        f[4].set(5, w.dd2_downed_t1);
        f[4].set(6, w.dd2_downed_t2);
        f[4].set(7, w.dd2_downed_t3);
        f[5].set(0, w.combat_book_was_used);
        f[5].set(1, crate::world_events::lanterns_up(&self.world_events));
        f[5].set(2, w.downed_tower_solar);
        f[5].set(3, w.downed_tower_vortex);
        f[5].set(4, w.downed_tower_nebula);
        f[5].set(5, w.downed_tower_stardust);
        f[5].set(6, w.force_halloween_for_today);
        f[5].set(7, w.force_xmas_for_today);
        f[6].set(0, w.bought_cat);
        f[6].set(1, w.bought_dog);
        f[6].set(2, w.bought_bunny);
        f[6].set(3, self.world_events.free_cake);
        f[6].set(4, w.seeds.contains(tr_core::seeds::SeedFlags::DRUNK));
        f[6].set(5, w.downed_empress_of_light);
        f[6].set(6, w.downed_queen_slime);
        f[6].set(7, w.seeds.contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY));
        f[7].set(0, w.seeds.contains(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY));
        f[7].set(1, w.seeds.contains(tr_core::seeds::SeedFlags::DONT_STARVE));
        f[7].set(2, w.downed_deerclops);
        f[7].set(3, w.seeds.contains(tr_core::seeds::SeedFlags::NOT_THE_BEES));
        f[7].set(4, w.seeds.contains(tr_core::seeds::SeedFlags::REMIX));
        f[7].set(5, w.unlocked_slime_blue_spawn);
        f[7].set(6, w.combat_book_volume_two_was_used);
        f[7].set(7, w.peddlers_satchel_was_used);
        f[8].set(0, w.unlocked_slime_green_spawn);
        f[8].set(1, w.unlocked_slime_old_spawn);
        f[8].set(2, w.unlocked_slime_purple_spawn);
        f[8].set(3, w.unlocked_slime_rainbow_spawn);
        f[8].set(4, w.unlocked_slime_red_spawn);
        f[8].set(5, w.unlocked_slime_yellow_spawn);
        f[8].set(6, w.unlocked_slime_copper_spawn);
        f[8].set(7, w.fast_forward_to_dusk);
        f[9].set(0, w.seeds.contains(tr_core::seeds::SeedFlags::NO_TRAPS));
        f[9].set(1, w.seeds.contains(tr_core::seeds::SeedFlags::ZENITH));
        f[9].set(2, w.unlocked_truffle_spawn);
        f[9].set(3, w.micro_seeds.contains(tr_core::seeds::MicroSeedFlags::VAMPIRISM));
        f[9].set(4, w.micro_seeds.contains(tr_core::seeds::MicroSeedFlags::WORLD_IS_INFECTED));
        f[9].set(5, w.micro_seeds.contains(tr_core::seeds::MicroSeedFlags::TEAM_BASED_SPAWNS));
        f[9].set(6, w.seeds.contains(tr_core::seeds::SeedFlags::SKYBLOCK));
        f[9].set(7, w.micro_seeds.contains(tr_core::seeds::MicroSeedFlags::DUAL_DUNGEONS));
        f[10].set(0, w.skyblock_low_tiles);
        f[10].set(1, w.micro_seeds.contains(tr_core::seeds::MicroSeedFlags::ENDLESS_HALLOWEEN));
        f[10].set(2, w.micro_seeds.contains(tr_core::seeds::MicroSeedFlags::ENDLESS_CHRISTMAS));
        f[10].set(3, w.micro_seeds.contains(tr_core::seeds::MicroSeedFlags::MORE_LIGHTNING));
        f[10].set(4, w.micro_seeds.contains(tr_core::seeds::MicroSeedFlags::NO_LIGHTNING));
        f[10].set(5, w.no_spiders_seed);
        let mut backgrounds = [0u8; 13];
        backgrounds[0] = w.forest_bg_styles[0];
        backgrounds[1] = w.forest_bg_styles[1];
        backgrounds[2] = w.forest_bg_styles[2];
        backgrounds[3] = w.forest_bg_styles[3];
        backgrounds[4] = w.corrupt_bg_style;
        backgrounds[5] = w.jungle_bg_style;
        backgrounds[6] = w.snow_bg_style;
        backgrounds[7] = w.hallow_bg_style;
        backgrounds[8] = w.crimson_bg_style;
        backgrounds[9] = w.desert_bg_style;
        backgrounds[10] = w.ocean_bg_style;
        backgrounds[11] = w.mushroom_bg_style;
        backgrounds[12] = w.underworld_bg_style;
        let o = &w.ore_tiers;
        net::WorldInfo {
            time: w.time as i32,
            day_time: w.day_time,
            blood_moon: w.blood_moon,
            eclipse: w.eclipse,
            moon_phase: w.moon_phase as u8,
            max_tiles_x: w.width as i16,
            max_tiles_y: w.height as i16,
            spawn_tile_x: w.spawn_x as i16,
            spawn_tile_y: w.spawn_y as i16,
            world_surface: w.world_surface as i16,
            rock_layer: w.rock_layer as i16,
            world_id: w.world_id,
            world_name: w.name.clone(),
            game_mode: w.game_mode.clamp(0, u8::MAX as i32) as u8,
            unique_id: w.unique_id,
            generator_version: w.generator_version,
            moon_type: w.moon_type,
            backgrounds,
            ice_back_style: w.ice_back_style as u8,
            jungle_back_style: w.jungle_back_style as u8,
            hell_back_style: w.hell_back_style as u8,
            wind_speed_target: self.wind.speed_target,
            num_clouds: self.cloud_field.num_clouds.clamp(0, u8::MAX as i32) as u8,
            tree_x: w.tree_x,
            tree_style: [
                w.tree_style[0] as u8,
                w.tree_style[1] as u8,
                w.tree_style[2] as u8,
                w.tree_style[3] as u8,
            ],
            cave_back_x: [w.cave_back_x[0], w.cave_back_x[1], w.cave_back_x[2]],
            cave_back_style: [
                w.cave_back_style[0] as u8,
                w.cave_back_style[1] as u8,
                w.cave_back_style[2] as u8,
                w.cave_back_style[3] as u8,
            ],
            tree_tops: w.tree_tops.map(|v| v as u8),
            max_raining: if self.rain.is_raining() {
                self.rain.max_raining()
            } else {
                0.0
            },
            world_flags: f,
            sundial_cooldown: w.sundial_cooldown,
            moondial_cooldown: w.moondial_cooldown,
            saved_ore_tiers: [
                o.copper as i16,
                o.iron as i16,
                o.silver as i16,
                o.gold as i16,
                o.cobalt as i16,
                o.mythril as i16,
                o.adamantite as i16,
            ],
            invasion_type: w.invasion_type as i8,
            lobby_id: 0,
            sandstorm_severity: self.sandstorm.intended_severity,
            extra_spawn_points: w.extra_spawn_points.clone(),
            dungeon_x: w.dungeon_x as i16,
            dungeon_y: w.dungeon_y as i16,
        }
    }

    /// Host side: a client's module arrives (`NetManager.Read` on the server).
    /// Text runs the chat command on the host and relays the result from a
    /// scratch monitor (broadcast lines to every client, targeted replies to
    /// the requester only — `ChatHelper.SendChatMessageToClient`), Ping is
    /// relayed to every other client (and added to a listen host's map pool),
    /// Particles rebroadcast, Ambience is refused like the C#'s
    /// `Deserialize` (`NetAmbienceModule.cs:23-26`), unknown ids are ignored
    /// (`NetManager.cs:55-58`).
    pub(crate) fn host_module(
        &mut self,
        server: &net::Server,
        from: u32,
        module: u16,
        body: &[u8],
    ) {
        let mut r = net::NetReader::new(body);
        match module {
            module_id::TEXT => {
                let Some(msg) = ChatMessage::read_from(&mut r) else {
                    return;
                };
                let ChatMessage { command, text } = msg;
                let name = server.slot_name(from);
                match command.as_str() {
                    // `ChatCommandProcessor.cs:100-110` — an unknown/blank id
                    // falls back to the default `Say`. `SayChatCommand`
                    // (`SayChatCommand.cs:9-18`) broadcasts the BARE text AS
                    // the sender with `Player.ChatColor()`; each receiver
                    // prepends the name tag (`ChatHelper.cs:86-88`, F2/F3).
                    "" | "Say" => self.host_relay_say(server, from, &name, text),
                    // `PartyChatCommand.ProcessIncomingMessage`
                    // (`PartyChatCommand.cs:11-33`): team 0 -> the no-team
                    // error to the sender only; otherwise fan out to every
                    // member of the team (sender included) in
                    // `Main.teamColor[team]`.
                    "Party" => {
                        let team = self
                            .remote_players
                            .get(&from)
                            .map(|p| p.team as u8)
                            .unwrap_or(0);
                        if team == 0 {
                            // `PartyChatCommand.SendNoTeamError` (`:41`):
                            // `Lang.mp[10].ToNetworkText()` = `NetworkText.FromKey`
                            // ("LegacyMultiplayer.10") — mode 2, so each client
                            // localizes it in its own culture.
                            server.send(
                                from,
                                &S2c::NetModule {
                                    module: module_id::TEXT,
                                    body: ServerMessage::keyed_body(
                                        255,
                                        "LegacyMultiplayer.10",
                                        net::Rgb(
                                            crate::chat::COLOR_SERVER_MESSAGE[0],
                                            crate::chat::COLOR_SERVER_MESSAGE[1],
                                            crate::chat::COLOR_SERVER_MESSAGE[2],
                                        ),
                                    ),
                                },
                            );
                        } else if !text.is_empty() {
                            let color = crate::chat::team_color(team);
                            let sm = ServerMessage {
                                author: from as u8,
                                text,
                                color: net::Rgb(color[0], color[1], color[2]),
                            };
                            let frame = S2c::NetModule {
                                module: module_id::TEXT,
                                body: sm.encode(),
                            };
                            // Slot 0 is the host's own player, not a client.
                            let host_team =
                                self.player.as_ref().map(|p| p.team as u8).unwrap_or(0);
                            if host_team == team {
                                // `ChatHelper.DisplayMessage` (`ChatHelper.cs:86-88`):
                                // the host's client is an ordinary receiver, so
                                // the peer's overhead is armed and the name is
                                // the escaped `[n:name]` tag (`NameTagHandler.cs:13-16`).
                                if let Some(rp) = self.remote_players.get_mut(&from) {
                                    crate::ui::chat_overhead::arm_remote_overhead(
                                        rp, &sm.text, color,
                                    );
                                }
                                self.chat.new_text_wire_rng(
                                    format!("{} {}", crate::chat::name_tag(&name), sm.text),
                                    sm.text.clone(),
                                    color,
                                    self.rngs.global(),
                                );
                            }
                            for peer in 1..255u32 {
                                let peer_team = self
                                    .remote_players
                                    .get(&peer)
                                    .map(|p| p.team as u8)
                                    .unwrap_or(0);
                                if peer_team == team {
                                    server.send(peer, &frame);
                                }
                            }
                        }
                    }
                    // Every registered command id: `ProcessIncomingMessage`
                    // runs it on the host with the sender's name
                    // (`ChatCommandProcessor.cs:99-111`); an UNKNOWN id falls
                    // back to `_defaultCommand`, `SayChatCommand`
                    // (`ChatInitializer.cs:29`), which broadcasts as the
                    // SENDER (author = clientId, not 255 — AUDIT a18-265).
                    other => {
                        if !REGISTERED_COMMANDS.contains(&other) {
                            self.host_relay_say(server, from, &name, text);
                            return;
                        }
                        // `RPS`/`Emoji` have an empty `ProcessIncomingMessage`
                        // (`RockPaperScissorsCommand.cs:8-10`,
                        // `EmojiCommand.cs:42-44`): the outgoing side already
                        // made/requested the bubble, so a relayed copy is a
                        // no-op on the host.
                        if crate::chat::command_runs_on_outgoing_side(other) {
                            return;
                        }
                        // A09-0149 — `BossDamageCommand.ProcessIncomingMessage`
                        // (`BossDamageCommand.cs:11-25`) sends each finished
                        // tracker's `GetReport(Main.player[i])` to every ACTIVE
                        // player slot `i` (targeted, own-name row highlighted per
                        // recipient). The scratch monitor's `boss_damage_reports`
                        // is empty on the host, so run the real per-recipient
                        // fan-out from `npc_damage_trackers.recent_finished`.
                        if other == "BossDamage" {
                            self.host_broadcast_boss_damage(server);
                            return;
                        }
                        // The command runs into a SCRATCH monitor: the C#
                        // server (`Main.dedServ`, Host&Play included) writes
                        // broadcast lines to the clients (`BroadcastChatMessage`)
                        // and targeted replies (`/help`, `/playing` ->
                        // `SendChatMessageToClient`, `ChatHelper.cs:28-44`) only
                        // to the requester — nothing lands in a server chat log,
                        // and the host's 500-line `RemadeChatMonitor` cap cannot
                        // swallow the relay (AUDIT a18-081/a18-194).
                        let deaths = self
                            .remote_players
                            .get(&from)
                            .map(|p| (p.deaths_pve, p.deaths_pvp));
                        let mut scratch = crate::chat::ChatMonitor::default();
                        // `ListPlayersCommand.cs:14-16`, `AllDeathCommand.cs:
                        // 12-25`, `AllPVPDeathCommand.cs:12-25`: the command
                        // walks every ACTIVE `Main.player` slot in slot order —
                        // the host's own player at slot 0 (Host&Play) plus each
                        // in-world server slot with its peer snapshot's death
                        // counters (`Main.player[id].active` on a server is
                        // the IN_WORLD state, `MessageBuffer.cs:1128`).
                        if let Some(p) = self.player.as_ref() {
                            scratch.command_roster.push((
                                self.player_name.clone(),
                                p.deaths_pve.min(i16::MAX as i32) as i16,
                                p.deaths_pvp.min(i16::MAX as i32) as i16,
                            ));
                        }
                        let mut roster_slots = server.slot_ids();
                        roster_slots.sort_unstable();
                        for slot in roster_slots {
                            if server.state(slot) < net::slot_state::IN_WORLD {
                                continue;
                            }
                            let (pve, pvp) = self
                                .remote_players
                                .get(&slot)
                                .map_or((0, 0), |p| (p.deaths_pve, p.deaths_pvp));
                            scratch
                                .command_roster
                                .push((server.slot_name(slot), pve, pvp));
                        }
                        // The relayed commands draw the bare-`Main.rand`
                        // stand-in (outside every swap — `app/rng.rs`'s
                        // `global`).
                        // `Death`/`PVPDeath`/`AllDeath` read the SENDER's
                        // counters (`DeathCommand.cs:11`, `PVPDeathCommand.cs:11`,
                        // `AllDeathCommand.cs:12-26`), carried on the peer's
                        // `net::PlayerNet` snapshot — not the host's player.
                        scratch.execute_command_with_deaths(
                            other,
                            &text,
                            &name,
                            self.rngs.global(),
                            &mut self.emotes,
                            None,
                            deaths,
                        );
                        // `chat.messages` is newest-first (`chat.rs:789-791`,
                        // insert at 0), but the C# broadcasts each produced
                        // line in call order (`AllDeathCommand.cs:14-25`), so
                        // walk the scratch log back to front.
                        let new_lines: Vec<(String, [u8; 3], bool, Option<crate::chat::WireText>)> =
                            scratch
                                .messages
                                .iter()
                                .rev()
                                .map(|l| {
                                    (l.original.clone(), l.color, l.broadcast, l.wire_text.clone())
                                })
                                .collect();
                        for (text, color, broadcast, wire) in new_lines {
                            let rgb = net::Rgb(color[0], color[1], color[2]);
                            // `NetTextModule.SerializeServerMessage`
                            // (`NetTextModule.cs:24-31`): the command's
                            // Formattable/Key `NetworkText` goes out with its
                            // real mode (`NetworkText.Serialize`); only
                            // literal lines (`/playing`, `/emote`, ...) use
                            // mode 0.
                            let msg = S2c::NetModule {
                                module: module_id::TEXT,
                                body: match &wire {
                                    Some(w) => ServerMessage::net_text_body(255, w, rgb),
                                    None => ServerMessage {
                                        author: 255,
                                        text: text.clone(),
                                        color: rgb,
                                    }
                                    .encode(),
                                },
                            };
                            if broadcast {
                                // `ChatHelper.BroadcastChatMessage`
                                // (`ChatHelper.cs:46-63`): every client (the
                                // Host&Play host's own player is a client of
                                // its server, so its log shows the line).
                                self.chat.new_text_rng(text, color, self.rngs.global());
                                server.broadcast(&msg);
                            } else {
                                // `ChatHelper.SendChatMessageToClient`
                                // (`ChatHelper.cs:28-44`): the requester only;
                                // the host's own log stays clean.
                                server.send(from, &msg);
                            }
                        }
                    }
                }
            }
            module_id::PING => {
                // `NetPingModule.Deserialize` (`NetPingModule.cs:16-28`): on a
                // server (`Main.dedServ`, which includes the Host&Play server
                // — `Main.cs:5479`) the marker is broadcast to every client
                // but the sender; a client adds it to `Main.Pings`. The port's
                // listen host with a local player is both: relay ALWAYS, and
                // add the marker to the host's own map pool (the host client
                // receives its own server's broadcast; AUDIT a18-080).
                let Some(p) = Ping::read_from(&mut r) else {
                    return;
                };
                server.broadcast_except(
                    &S2c::NetModule {
                        module,
                        body: Ping { x: p.x, y: p.y }.encode(),
                    },
                    from,
                );
                if self.player.is_some() {
                    if let Some(m) = self.map.as_mut() {
                        m.add_ping([p.x, p.y]);
                    }
                }
            }
            module_id::PARTICLES => {
                let Some(p) = Particles::read_from(&mut r) else {
                    return;
                };
                server.broadcast_except(
                    &S2c::NetModule {
                        module,
                        body: p.encode(),
                    },
                    from,
                );
                // A09-0150 — `NetParticlesModule.Deserialize`
                // (`NetParticlesModule.cs:22-28`): on a Host&Play server the
                // host's own client is the loopback peer at slot 0 and receives
                // the `Broadcast(..., userId)` (not the ignored sender), so it
                // runs `SpawnParticlesDirect` like `client_module`'s arm. The
                // port has no separate host client process, so spawn here when
                // a local player is present (the PING loopback precedent).
                if self.player.is_some() {
                    let settings = crate::orchestrator_dust::OrchestraSettings {
                        position: Vec2::new(p.x, p.y),
                        movement: Vec2::new(p.vx, p.vy),
                        info: p.info,
                        invoker: p.invoker,
                    };
                    let ctx = self.spawn_ctx();
                    let disco = self.disco;
                    // A09-0152 — full synced slot table, not the 1-element
                    // `[self.player]` slice (remote invokers resolve too).
                    with_particle_players(
                        self.local_id,
                        self.player.as_ref(),
                        &self.remote_players,
                        &self.world,
                        p.kind,
                        |players| {
                            crate::orchestrator_dust::spawn_orchestra(
                                p.kind,
                                &settings,
                                self.rngs.global(),
                                disco,
                                &mut self.dust,
                                &mut self.gore,
                                &ctx,
                                &self.world,
                                players,
                                self.settings.flashy_effects_world,
                                self.scene_state.shimmer_alpha,
                                Some(&mut self.audio),
                            );
                        },
                    );
                }
            }
            module_id::AMBIENCE => {
                // The C# refuses ambience messages on a server
                // (`NetAmbienceModule.cs:23-26`): the host is the only
                // spawner and broadcasts its own.
            }
            // The C# server handles the banner ClaimRequest
            // (`BannerSystem.cs:109-111`) and the crafting request
            // (`CraftingRequests.cs:76-79`); the leashed/scan arms return false
            // on a server (`LeashedEntity.cs:25-28`, `UnbreakableWallScan.cs:
            // 13-16`). R-L7-5.
            module_id::BANNERS => {
                let Some(msg) = BannerMessage::read_from(&mut r) else {
                    return;
                };
                if let BannerMessage::ClaimRequest { banner, amount } = msg {
                    let (granted, refused) =
                        self.banners.handle_banner_claim_request(banner as i32, amount);
                    if granted > 0 {
                        // `:306-309` — the claimable broadcast, then the
                        // granted response to the requester.
                        server.broadcast(&S2c::NetModule {
                            module: module_id::BANNERS,
                            body: BannerMessage::ClaimCount {
                                banner,
                                count: self.banners.claimable(banner as i32),
                            }
                            .encode(),
                        });
                        server.send(
                            from,
                            &S2c::NetModule {
                                module: module_id::BANNERS,
                                body: BannerMessage::ClaimResponse {
                                    banner,
                                    amount: granted,
                                    granted: true,
                                }
                                .encode(),
                            },
                        );
                    }
                    // `:320-323` — the refused remainder.
                    if refused > 0 {
                        server.send(
                            from,
                            &S2c::NetModule {
                                module: module_id::BANNERS,
                                body: BannerMessage::ClaimResponse {
                                    banner,
                                    amount: refused,
                                    granted: false,
                                }
                                .encode(),
                            },
                        );
                    }
                }
            }
            module_id::CRAFTING_REQUESTS => {
                let Some(req) = CraftingRequest::read_from(&mut r) else {
                    return;
                };
                let approved = self.host_crafting_request(server, from, &req);
                server.send(
                    from,
                    &S2c::NetModule {
                        module: module_id::CRAFTING_REQUESTS,
                        body: CraftingResponse(approved).encode(),
                    },
                );
            }
            module_id::LEASHED_ENTITY => {
                // `LeashedEntity.cs:25-28` — a server returns false.
                let _ = LeashedMessage::read_from(&mut r);
            }
            module_id::UNBREAKABLE_WALL => {
                // A server refuses the whole module (`:13-16`).
            }
            module_id::CREATIVE_POWERS => {
                // A08-0011 — `NetCreativePowersModule.Deserialize`
                // (`NetCreativePowersModule.cs:16-25`) on the server
                // (`Main.netMode == 2`): `[u16 wire id]` + the power's own
                // `DeserializeNetMessage` body. Every family checks the
                // sender's permission (`CreativePowersHelper.
                // IsAvailableForPlayer`, `CreativePowersHelper.cs:182-197`,
                // `Main.countsAsHostForGameplay[userId]` on the host) and a
                // shared power re-broadcasts its frame (`CreativePowers.cs:
                // 481-494, 568-582`).
                let Some(id) = r.u16() else { return };
                let Some(power) = crate::creative::wire_power(id) else {
                    return;
                };
                let counts_as_host = self
                    .remote_players
                    .get(&from)
                    .is_some_and(|p| p.counts_as_host);
                let available = self
                    .creative_powers
                    .is_available_for_player(power, counts_as_host);
                let my_player = self.local_id as u8;
                match power {
                    // `ASharedTogglePower.DeserializeNetMessage`
                    // (`CreativePowers.cs:481-494`): `[bool state]`; the
                    // server sets and re-broadcasts the same frame.
                    PowerId::FreezeTime
                    | PowerId::FreezeRain
                    | PowerId::FreezeWind
                    | PowerId::StopBiomeSpread => {
                        let Some(on) = r.bool() else { return };
                        if !available {
                            return;
                        }
                        let mut body = id.to_le_bytes().to_vec();
                        body.push(u8::from(on));
                        self.creative_powers.set(power, PowerState::Toggle(on));
                        server.broadcast(&S2c::NetModule {
                            module: module_id::CREATIVE_POWERS,
                            body,
                        });
                    }
                    // `APerPlayerTogglePower.DeserializeNetMessage`
                    // (`:53-76`): SyncEveryone (`:78-102`) or SyncOnePlayer.
                    // On the server `playerIndex = userId` (`:66`) and the
                    // permission gate refuses before `SetEnabledState`
                    // (`:104-115`), which re-broadcasts `[1][player][state]`.
                    PowerId::Godmode | PowerId::FarPlacementRange => {
                        let Some(sub) = r.u8() else { return };
                        match sub {
                            0 => {
                                // Clients only send SyncOnePlayer; drain the
                                // 32-byte mask (`:80-85`) without touching
                                // the host's folded (local-player) row.
                                for _ in 0..32 {
                                    if r.u8().is_none() {
                                        return;
                                    }
                                }
                            }
                            1 => {
                                let Some(_sent) = r.u8() else { return };
                                let Some(on) = r.bool() else { return };
                                if !available {
                                    return;
                                }
                                // `SetEnabledState(playerIndex = userId,
                                // state)` (`:66`, `:72`, `:104-115`).
                                let mut body = id.to_le_bytes().to_vec();
                                body.push(1);
                                body.push(from as u8);
                                body.push(u8::from(on));
                                let _ = self
                                    .creative_powers
                                    .deserialize_net_message(&body, my_player);
                                server.broadcast(&S2c::NetModule {
                                    module: module_id::CREATIVE_POWERS,
                                    body,
                                });
                            }
                            _ => {}
                        }
                    }
                    // `ASharedButtonPower.DeserializeNetMessage`
                    // (`:407-413`): no payload; on the server `UsePower` →
                    // `Main.SkipToTime` (`:776-781`), whose `SendData(7)`
                    // re-pushes the world header to clients.
                    PowerId::SetDay
                    | PowerId::SetNight
                    | PowerId::SetNoon
                    | PowerId::SetMidnight => {
                        if available && self.set_time_of_day(power) {
                            // C0222 (AUDIT-5) — `Main.SkipToTime`
                            // (`Main.cs:67036-67039`): `if (netMode == 2)
                            // NetMessage.TrySendData(7);`. `self.net` is `Off`
                            // during the host dispatch, so push the fresh
                            // header through the server passed into this call.
                            if !self.rain.is_raining() {
                                self.world.max_raining = 0.0;
                            }
                            let info = self.host_world_info();
                            server.broadcast(&S2c::WorldInfo(Box::new(info)));
                        }
                    }
                    // `ASharedSliderPower.DeserializeNetMessage` (`:568-582`):
                    // `[f32 cache]`; the server stores the cache, runs
                    // `UpdateInfoFromSliderValueCache` and broadcasts the
                    // same cache.
                    PowerId::WindStrength
                    | PowerId::RainStrength
                    | PowerId::TimeRate
                    | PowerId::Difficulty => {
                        let Some(cache) = r.f32() else { return };
                        if !available {
                            return;
                        }
                        let mut body = id.to_le_bytes().to_vec();
                        body.extend_from_slice(&cache.to_le_bytes());
                        let (_, effect) = self
                            .creative_powers
                            .deserialize_net_message_effect(&body, my_player);
                        self.apply_creative_power_effect(effect);
                        server.broadcast(&S2c::NetModule {
                            module: module_id::CREATIVE_POWERS,
                            body,
                        });
                    }
                    // `APerPlayerSliderPower.DeserializeNetMessage`
                    // (`:236-254`): `[byte player][f32 cache]`; on the
                    // server `num = userId` (`:242`) and the permission gate
                    // refuses first (`:243-246`). No broadcast.
                    PowerId::SpawnRate => {
                        let Some(_sent) = r.u8() else { return };
                        let Some(cache) = r.f32() else { return };
                        if !available {
                            return;
                        }
                        let mut body = id.to_le_bytes().to_vec();
                        body.push(from as u8);
                        body.extend_from_slice(&cache.to_le_bytes());
                        let _ = self
                            .creative_powers
                            .deserialize_net_message(&body, my_player);
                    }
                }
            }
            module_id::TELEPORT_PYLON => {
                // A08-0004 — `NetTeleportPylonModule.Deserialize`
                // (`NetTeleportPylonModule.cs:36-80`): `[byte sub][short x]
                // [short y][byte type]`. `PylonWasAdded`/`PylonWasRemoved`
                // (`0`/`1`) are client-bound (a server returns false for them,
                // `:42-59`); sub `2` (`PlayerRequestsTeleport`, `:68-76`) runs
                // the server's `HandleTeleportRequest(info, userId)`.
                let Some(sub) = r.u8() else { return };
                let (Some(x), Some(y), Some(style)) = (r.i16(), r.i16(), r.u8()) else {
                    return;
                };
                if sub != 2 {
                    return;
                }
                // `(TeleportPylonType)reader.ReadByte()`: the unchecked
                // byte-typed cast keeps any undefined byte as `Unknown(raw)`.
                let pylon_type = tr_core::pylons::PylonType::from_id(style)
                    .unwrap_or(tr_core::pylons::PylonType::Unknown(style));
                self.host_pylon_teleport_request(
                    server,
                    from,
                    tr_core::pylons::PylonInfo { x, y, pylon_type },
                );
            }
            module_id::CREATIVE_UNLOCKS_REPORT => {
                // A09-0151 — `NetCreativeUnlocksPlayerReportModule.Deserialize`
                // (`NetCreativeUnlocksPlayerReportModule.cs:17-34`) on the
                // server (`Main.dedServ`): `[byte userId][ushort itemId]
                // [ushort amount]`, `num = userId`, then
                // `Broadcast(SerializeSacrificeRequest(num, itemId, amount), num)`
                // — the sender's slot is authoritative and the frame goes to
                // every OTHER client. The host's own client (slot `local_id`)
                // receives the broadcast and applies the team-gated
                // `RegisterItemSacrifice` below. (`NetCreativeUnlocksModule`,
                // module 5, returns false on a server: :19-22, no host arm.)
                let (Some(_sent_user), Some(item_id), Some(amount)) = (r.u8(), r.u16(), r.u16())
                else {
                    return;
                };
                let mut body = vec![from as u8];
                body.extend_from_slice(&item_id.to_le_bytes());
                body.extend_from_slice(&amount.to_le_bytes());
                server.broadcast_except(
                    &S2c::NetModule {
                        module: module_id::CREATIVE_UNLOCKS_REPORT,
                        body,
                    },
                    from,
                );
                // Host-client loopback (`NetCreativeUnlocksPlayerReportModule
                // .cs:28-32`): `LocalPlayer.team > 0 && == player[num].team`.
                let local_team = self
                    .player
                    .as_ref()
                    .map_or(0, |p| p.team);
                if local_team > 0
                    && self
                        .remote_players
                        .get(&from)
                        .is_some_and(|p| p.team == local_team)
                {
                    let name = self
                        .remote_players
                        .get(&from)
                        .map(|p| p.name.clone())
                        .filter(|n| !n.is_empty())
                        .unwrap_or_else(|| server.slot_name(from));
                    self.research.register_teammate_unlock(
                        item_id,
                        u32::from(amount),
                        &name,
                    );
                }
            }
            _ => {}
        }
    }

    /// `SayChatCommand.ProcessIncomingMessage` (`SayChatCommand.cs:9-18`) on
    /// the server: `ChatHelper.BroadcastChatMessageAs(clientId,
    /// NetworkText.FromLiteral(text), Main.player[clientId].ChatColor())` —
    /// the BARE text with the SENDER's slot as the author and colour, so each
    /// receiver prepends the name tag (`ChatHelper.cs:84-88`). The host's own
    /// player shows the prefixed line locally (`ChatHelper.DisplayMessage`).
    fn host_relay_say(&mut self, server: &net::Server, from: u32, name: &str, text: String) {
        let color = self.sender_chat_color(from);
        // `ChatHelper.DisplayMessage` (`ChatHelper.cs:86-88`) for the host's
        // client: author `from` is a remote `Main.player[from]` slot, so its
        // overhead is armed and the line carries the escaped `[n:name]` tag
        // (`NameTagHandler.cs:13-16`), not a raw `<name>`.
        if let Some(rp) = self.remote_players.get_mut(&from) {
            crate::ui::chat_overhead::arm_remote_overhead(rp, &text, color);
        }
        self.chat.new_text_wire_rng(
            format!("{} {text}", crate::chat::name_tag(name)),
            text.clone(),
            color,
            self.rngs.global(),
        );
        server.broadcast(&S2c::NetModule {
            module: module_id::TEXT,
            body: ServerMessage {
                author: from as u8,
                text,
                color: net::Rgb(color[0], color[1], color[2]),
            }
            .encode(),
        });
    }

    /// `Player.ChatColor()` (`Player.cs:35074-35082`): difficulty 1 →
    /// `Main.mcColor`, 2 → `Main.hcColor`, else `Color.White`. The sender's
    /// `difficulty` rides `net::PlayerNet` (the `4 PlayerInfo` decode,
    /// `MessageBuffer.cs:348-366`).
    fn sender_chat_color(&self, from: u32) -> [u8; 3] {
        let difficulty = self
            .remote_players
            .get(&from)
            .map_or(0, |p| p.difficulty.clamp(0, u8::MAX as i32) as u8);
        crate::chat::chat_color(difficulty)
    }

    /// The module-6 slider side effect (`CreativePowers.cs:1207-1210` wind
    /// target, `:1339-1349` rain ladder) shared by the client receive arm
    /// (`client_module`) and the host apply+broadcast arm (`host_module`).
    fn apply_creative_power_effect(&mut self, effect: Option<crate::creative::NetPowerEffect>) {
        match effect {
            Some(crate::creative::NetPowerEffect::SetWindTarget(target)) => {
                self.wind.speed_current = target;
                self.wind.speed_target = target;
            }
            Some(crate::creative::NetPowerEffect::SetRainCache(cache)) => {
                let luck = self.player.as_ref().map(|p| p.luck()).unwrap_or(0.0);
                // `Main.cs:66491`: the StartRain coin-rain broadcast
                // (`Lang.gen[93]`) is inside StartRain itself, so the
                // replicated slider path fires it too.
                let coin_before = self.world.coin_rain;
                let rng = self.rngs.global();
                self.rain.set_rain_power(
                    &mut Some(rng),
                    cache,
                    &mut self.world,
                    self.wind.remix_world,
                    luck,
                );
                if coin_before == 0 && self.world.coin_rain > 0 {
                    self.chat
                        .new_text(crate::lang::world_gen(93), [255, 200, 150]);
                }
            }
            None => {}
        }
    }

    /// `BossDamageCommand.ProcessIncomingMessage` (`BossDamageCommand.cs:11-25`)
    /// on the host: for every finished attempt in `RecentAttempts()` send
    /// `item.GetReport(Main.player[i])` in `ChatColors.World` to each ACTIVE
    /// player slot `i` (`ChatHelper.SendChatMessageToClient`, targeted, the
    /// own-name row highlighted per recipient). Active slots are the host's
    /// own player at `local_id` (Host&Play loopback) plus every IN_WORLD
    /// server slot in slot order (`Main.player[id].active` on a server is the
    /// IN_WORLD state, `MessageBuffer.cs:1128`). A09-0149.
    /// A09-0173: the report is `GetReport`'s `NetworkText.FromFormattable`
    /// (`NPCDamageTracker.cs:363-409`) — the wire frame keeps mode 1 with the
    /// keyed Title/KillTime/WorldCreditName substitutions so each client
    /// localizes them in its own culture (the host loopback resolves locally).
    pub(crate) fn host_broadcast_boss_damage(&mut self, server: &net::Server) {
        let color = crate::chat::COLOR_WORLD;
        let rgb = net::Rgb(color[0], color[1], color[2]);
        let mut recipients: Vec<(u32, String)> = Vec::new();
        if self.player.is_some() {
            recipients.push((self.local_id, self.player_name.clone()));
        }
        let mut slots = server.slot_ids();
        slots.sort_unstable();
        for slot in slots {
            if server.state(slot) < net::slot_state::IN_WORLD {
                continue;
            }
            let name = self
                .remote_players
                .get(&slot)
                .map(|p| p.name.clone())
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| server.slot_name(slot));
            recipients.push((slot, name));
        }
        for (slot, name) in recipients {
            let reports = self.npc_damage_trackers.recent_report_wires(&name);
            if reports.is_empty() {
                continue;
            }
            let is_local = slot == self.local_id;
            for report in reports {
                if is_local {
                    // `SendChatMessageToClientAs` → `DisplayMessage` →
                    // `NetworkText.ToString()` in the host's culture.
                    let rng = self.rngs.global();
                    self.chat.new_text_rng(report.resolve(), color, rng);
                } else {
                    let body = ServerMessage::net_text_body(255, &report, rgb);
                    server.send(
                        slot,
                        &S2c::NetModule {
                            module: module_id::TEXT,
                            body,
                        },
                    );
                }
            }
        }
    }

    /// Client side: a module arrives from the host.
    pub(crate) fn client_module(&mut self, module: u16, body: &[u8]) {
        let mut r = net::NetReader::new(body);
        match module {
            module_id::TEXT => {
                // A09-0148 — `ChatHelper.DisplayMessage` resolves the
                // `NetworkText` through `ToString()` with `Main.HidePassword`
                // (`NetworkText.cs:146-165`), not the unmasked `resolve()`.
                let Some(sm) = ServerMessage::read_from_with(&mut r, self.settings.hide_password)
                else {
                    return;
                };
                let color = [sm.color.0, sm.color.1, sm.color.2];
                // `ChatHelper.DisplayMessage` (`ChatHelper.cs:81-98`): the
                // packet's text is BARE. An author byte < 255 arms that
                // player's overhead and prepends `[n:name]`; 255 is the
                // server (no prefix). F3.
                let text = if sm.author < 255 {
                    if sm.author as u32 == self.local_id {
                        if let Some(p) = self.player.as_mut() {
                            crate::ui::chat_overhead::arm_overhead(p, &sm.text, color);
                        }
                    } else if let Some(rp) = self.remote_players.get_mut(&(sm.author as u32)) {
                        // `ChatHelper.cs:84-87`: the bubble is armed on
                        // `Main.player[messageAuthor]` for any author < 255,
                        // remote slots included.
                        crate::ui::chat_overhead::arm_remote_overhead(rp, &sm.text, color);
                    }
                    let name = self.author_name(sm.author);
                    format!("{} {}", crate::chat::name_tag(&name), sm.text)
                } else {
                    sm.text
                };
                self.chat.new_text_rng(text, color, self.rngs.global());
            }
            module_id::PING => {
                // `NetPingModule.Deserialize` on a peer (16-28;
                // `NetPingModule.cs:25`): `Main.Pings.Add(position)` - the
                // marker joins the world map's ping pool.
                let Some(sp) = Ping::read_from(&mut r) else {
                    return;
                };
                if let Some(m) = self.map.as_mut() {
                    m.add_ping([sp.x, sp.y]);
                }
            }
            module_id::AMBIENCE => {
                let Some(sp) = AmbienceSpawn::read_from(&mut r) else {
                    return;
                };
                let Some(ty) = sky_entity_type_from_byte(sp.kind) else {
                    return;
                };
                // `NetAmbienceModule.Deserialize` (`:27-37`): a Remix world
                // returns before queueing the spawn, so the packet is dropped
                // (the scheduler already consumed the seed upstream).
                if self.world.seeds.contains(tr_core::seeds::SeedFlags::REMIX) {
                    return;
                }
                // `NetAmbienceModule.Deserialize` (`:34-37`): the spawn is
                // queued (`Main.QueueMainThreadAction`) and runs after
                // `DoUpdate` with the end-of-tick player/wind/time state
                // (`ConsumeAllMainThreadActions`, `Main.cs:17063-17065`,
                // c0111); the packet's `playerId` selects the anchor
                // (`Main.player[playerId]`, `ambience_spawn_drain`).
                self.ambience.queue_spawn(ty, sp.seed, sp.player);
            }
            module_id::PARTICLES => {
                // `NetParticlesModule.Deserialize` (`NetParticlesModule.cs:17-31`)
                // on a peer: read the type + `ParticleOrchestraSettings`
                // (`:19-21`) and run `ParticleOrchestrator.SpawnParticlesDirect`
                // (`:28`) — the synchronous router (`orchestrator_dust::
                // spawn_orchestra`). The handler runs outside every
                // `SwapRandom`, so the draws ride the bare `Main.rand`
                // stand-in (`rngs.global()`); `WorldGen.genRand` is that same
                // `Main.rand` (A05-0001), so the tile sweeps draw on it too.
                let Some(p) = Particles::read_from(&mut r) else {
                    return;
                };
                let settings = crate::orchestrator_dust::OrchestraSettings {
                    position: Vec2::new(p.x, p.y),
                    movement: Vec2::new(p.vx, p.vy),
                    info: p.info,
                    invoker: p.invoker,
                };
                let ctx = self.spawn_ctx();
                let disco = self.disco;
                // A09-0152 — full synced slot table (`ParticleOrchestrator.cs:420`).
                with_particle_players(
                    self.local_id,
                    self.player.as_ref(),
                    &self.remote_players,
                    &self.world,
                    p.kind,
                    |players| {
                        crate::orchestrator_dust::spawn_orchestra(
                            p.kind,
                            &settings,
                            self.rngs.global(),
                            disco,
                            &mut self.dust,
                            &mut self.gore,
                            &ctx,
                            &self.world,
                            players,
                            self.settings.flashy_effects_world,
                            self.scene_state.shimmer_alpha,
                            Some(&mut self.audio),
                        );
                    },
                );
            }
            module_id::BESTIARY => {
                // `NetBestiaryModule.Deserialize`'s three arms
                // (`NetBestiaryModule.cs:47-71`): Kill -> `SetKillCountDirectly`,
                // Chat -> `Chats.SetWasChatWithDirectly`, Sight ->
                // `Sights.SetWasSeenDirectly` (a14-m01-4).
                let Some(bk) = BestiaryKill::read_from(&mut r) else {
                    return;
                };
                // `ContentSamples.NpcsByNetId[key].GetBestiaryCreditId()`
                // (`NetBestiaryModule.cs:52/60/67`): the credit is the net id's
                // ModifyNPCIds-folded credit string (`credit_id_for_net`), not a
                // kind->entry lookup — Hide critter credits (Duck2 363,
                // RedDragonfly 595-598/600, ...) have no own ENTRIES row but are
                // real tracker keys.
                let credit = crate::bestiary::credit_id_for_net(bk.npc_net_id as i32);
                if credit.is_empty() {
                    return;
                }
                match bk.kind {
                    // `:49-56`.
                    0 => {
                        // `NPCKillsTracker.cs:45`: the `ContainsKey` flag — only
                        // the first insertion of the credit id fires the 100 %
                        // achievement (`SetKillCountDirectly` `:47-50`).
                        let first = !self.bestiary.kills.contains_key(credit);
                        self.bestiary
                            .kills
                            .set_kill_count_directly(credit, bk.kill_count as i32);
                        // `SetKillCountDirectly`'s first-key hook
                        // (`NPCKillsTracker.cs:46-49`) — the client-side reach of
                        // `TryGrantingBestiary100PercentAchievement` (`:81-84`).
                        if first {
                            let _ = self.achievements.try_grant_bestiary_100(&self.bestiary);
                        }
                    }
                    // `:64-70` (Sight).
                    1 => {
                        self.bestiary.set_was_seen_directly(credit);
                        // `SetWasSeenDirectly`'s first-key hook
                        // (`NPCWasNearPlayerTracker.cs:47-50`) —
                        // `TryGrantingBestiary100PercentAchievement`.
                        let _ = self.achievements.try_grant_bestiary_100(&self.bestiary);
                    }
                    // `:57-63` (Chat).
                    2 => {
                        self.bestiary.set_was_chat_with_directly(credit);
                        // `SetWasChatWithDirectly`'s first-key hook
                        // (`NPCWasChatWithTracker.cs:36-39`) —
                        // `TryGrantingBestiary100PercentAchievement`.
                        let _ = self.achievements.try_grant_bestiary_100(&self.bestiary);
                    }
                    _ => {}
                }
            }
            module_id::CREATIVE_UNLOCKS => {
                // A09-0151 — `NetCreativeUnlocksModule.Deserialize`
                // (`NetCreativeUnlocksModule.cs:17-28`) on a client:
                // `[short item net id][ushort sacrificeCount]` →
                // `ItemPersistentIdsByNetIds[key]` (the port's
                // `itemdata::NAMES` row) →
                // `SetSacrificeCountDirectly(persistentId, sacrificeCount)`.
                // The C# throws on an unknown key (packet dropped); the port
                // validates and ignores it.
                let (Some(key), Some(count)) = (r.i16(), r.u16()) else {
                    return;
                };
                let Some(name) = usize::try_from(key)
                    .ok()
                    .and_then(|k| crate::itemdata::NAMES.get(k))
                    .copied()
                else {
                    return;
                };
                self.research
                    .set_sacrifice_count_directly(name, i32::from(count));
            }
            module_id::CREATIVE_UNLOCKS_REPORT => {
                // A09-0151 — `NetCreativeUnlocksPlayerReportModule.Deserialize`
                // (`NetCreativeUnlocksPlayerReportModule.cs:17-34`) on a peer:
                // `[byte userId][ushort itemId][ushort amount]`; when the local
                // player's team is non-zero and matches `Main.player[num].team`
                // the teammate's sacrifice registers (`RegisterItemSacrifice(
                // itemId, amount, player.name)`).
                let (Some(num), Some(item_id), Some(amount)) = (r.u8(), r.u16(), r.u16())
                else {
                    return;
                };
                let Some(local_team) = self
                    .player
                    .as_ref()
                    .map(|p| p.team)
                    .filter(|t| *t > 0)
                else {
                    return;
                };
                let (team, name) = if num as u32 == self.local_id {
                    (local_team, self.player_name.clone())
                } else {
                    self.remote_players
                        .get(&(num as u32))
                        .map_or((0, String::new()), |p| (p.team, p.name.clone()))
                };
                if team == local_team {
                    self.research.register_teammate_unlock(
                        item_id,
                        u32::from(amount),
                        &name,
                    );
                }
            }
            module_id::CREATIVE_PERMISSIONS => {
                // `NetCreativePowerPermissionsModule.cs:20-37`:
                // `[0][ushort id][byte level]` (server refuses it; client applies).
                self.creative_powers
                    .deserialize_permission_message(body, false);
            }
            module_id::CREATIVE_POWERS => {
                // `NetCreativePowersModule.cs:16-25`: `[ushort id]` + the
                // power's own `DeserializeNetMessage` body. The wind/rain
                // sliders' `UpdateInfoFromSliderValueCache` effects run here
                // (`CreativePowers.cs:1207-1210` wind target, `:1339-1349`
                // rain ladder), as the local-UI path does in journey_clicks.
                let my_player = self.local_id as u8;
                let (_, effect) = self
                    .creative_powers
                    .deserialize_net_message_effect(body, my_player);
                self.apply_creative_power_effect(effect);
            }
            module_id::TELEPORT_PYLON => {
                // `NetTeleportPylonModule.cs:36-80`: `[byte sub][short x]
                // [short y][byte type]`. The port's client pylon list is
                // scanned from the replicated tile entities, so the frame is
                // consumed (well-formed check) without a separate store.
                if r.u8().is_none() || r.i16().is_none() || r.i16().is_none() || r.u8().is_none()
                {
                    return;
                }
            }
            // R-L7-5 — the client-side banner/crafting/leashed/scan arms now
            // apply to the port stores (`App.banners`, `App.net_stores`).
            module_id::BANNERS => {
                let Some(msg) = BannerMessage::read_from(&mut r) else {
                    return;
                };
                match msg {
                    // `BannerSystem.cs:73-80` — `Load` + `Array.Clear(newBanner)`.
                    BannerMessage::FullState {
                        kill_counts,
                        claimable,
                    } => self.banners.load_full_state(&kill_counts, &claimable),
                    // `:86`.
                    BannerMessage::KillCount { banner, count } => {
                        self.banners.set_kill_count(banner as i32, count)
                    }
                    // `:94-107` — the new-banner edge pair.
                    BannerMessage::ClaimCount { banner, count } => {
                        self.banners.set_claim_count(banner as i32, count)
                    }
                    // `:117` — the granted/refused delivery.
                    BannerMessage::ClaimResponse {
                        banner,
                        amount,
                        granted,
                    } => {
                        crate::banners::handle_banner_claim_response(
                            self, banner as i32, amount, granted,
                        );
                    }
                    // A client never receives a ClaimRequest (`:109-111` has
                    // no `netMode` gate but the server is the only sender).
                    BannerMessage::ClaimRequest { .. } => {}
                }
            }
            module_id::CRAFTING_REQUESTS => {
                // `CraftingRequests.cs:69-72` — `HandleResponse`. The port's
                // click path crafts locally and never enqueues a remote
                // request (`CraftViaRequest` / `_pendingCrafts` /
                // `FakeCursorItem` are unported — accepted deviation,
                // ANALYSIS "The quickCraft / remote-craft half is out"), so
                // there is no pending craft to dequeue, grant or refund; the
                // response is validated and dropped consistently with that.
                let Some(resp) = CraftingResponse::read_from(&mut r) else {
                    return;
                };
                log::debug!("net: crafting request response approved={}", resp.0);
            }
            module_id::LEASHED_ENTITY => {
                let Some(msg) = LeashedMessage::read_from(&mut r) else {
                    return;
                };
                match msg {
                    LeashedMessage::Remove { slot } => {
                        self.net_stores.leashed.remove(&slot);
                    }
                    LeashedMessage::FullSync {
                        slot,
                        kind,
                        anchor_x,
                        anchor_y,
                        payload,
                    } => {
                        // `LeashedEntity.cs:84-101` (`HandleFullSync`): an
                        // existing slot must match the registry type and
                        // anchor (`:96-99` throws) — reject/log instead of
                        // overwriting; a fresh slot is created as in `:91-95`.
                        if let Some(existing) = self.net_stores.leashed.get(&slot) {
                            if existing.kind != kind
                                || existing.anchor_x != anchor_x
                                || existing.anchor_y != anchor_y
                            {
                                log::warn!(
                                    "net: leashed full sync mismatch slot={slot} existing={}#({},{}) new={kind}#({anchor_x},{anchor_y})",
                                    existing.kind,
                                    existing.anchor_x,
                                    existing.anchor_y,
                                );
                                return;
                            }
                        }
                        self.net_stores.leashed.insert(
                            slot,
                            LeashedEntity {
                                kind,
                                anchor_x,
                                anchor_y,
                                payload,
                            },
                        );
                    }
                    LeashedMessage::PartialSync {
                        slot,
                        kind,
                        payload,
                    } => {
                        // `LeashedEntity.cs:103-111` (`HandlePartialSync`):
                        // only an EXISTING slot with the same type is
                        // updated (`:105-109` throws on a missing slot or a
                        // type mismatch) — never create one, keep the stored
                        // anchor (`kind` is not rewritten).
                        let Some(e) = self.net_stores.leashed.get_mut(&slot) else {
                            log::warn!("net: leashed partial sync for unknown slot {slot}");
                            return;
                        };
                        if e.kind != kind {
                            log::warn!(
                                "net: leashed partial sync mismatch slot={slot} existing={} new={kind}",
                                e.kind
                            );
                            return;
                        }
                        e.payload = payload;
                    }
                }
            }
            module_id::UNBREAKABLE_WALL => {
                let Some(msg) = UnbreakableWall::read_from(&mut r) else {
                    return;
                };
                self.net_stores
                    .unbreakable_walls
                    .insert(msg.player, msg.inside);
            }
            _ => {}
        }
    }

    /// `CraftingRequests.HandleRequest` (`CraftingRequests.cs:307-320`) — the
    /// server half of module 12: verify every requested ingredient against the
    /// named chests, then consume it and broadcast each touched `32` slot
    /// (`:282-285`). The request body's `itemIdOrRecipeGroup` uses the C#
    /// `RecipeGroup.FakeItemIdOffset = 1000000` (`RecipeGroup.cs:108`), so the
    /// check reuses the crafting [`crate::craft::Requirement::matches`].
    /// R-L7-5.
    fn host_crafting_request(
        &mut self,
        server: &net::Server,
        from: u32,
        req: &CraftingRequest,
    ) -> bool {
        let Some(updates) = self.consume_crafting_request_from(req, from) else {
            return false;
        };
        for item in updates {
            // `NetMessage.SendData(32, -1, -1, null, chestIndex, i)`.
            server.broadcast(&S2c::ChestItem(item));
        }
        true
    }

    /// The pure verify+consume half of [`App::host_crafting_request`]: returns
    /// the changed `32` slot records, or `None` when an ingredient is missing.
    /// The requester is the local player (the click path and the tests).
    pub(crate) fn consume_crafting_request(
        &mut self,
        req: &CraftingRequest,
    ) -> Option<Vec<net::ChestItem>> {
        self.consume_crafting_request_from(req, self.local_id)
    }

    /// [`App::consume_crafting_request`] with the requesting player's slot
    /// (`CanCraftFromChest`'s `whoAmI`, `CraftingRequests.cs:295`).
    pub(crate) fn consume_crafting_request_from(
        &mut self,
        req: &CraftingRequest,
        from: u32,
    ) -> Option<Vec<net::ChestItem>> {
        const FAKE_ITEM_ID_OFFSET: i32 = 1_000_000;
        // `HandleRequest`'s `chests.RemoveAll((chest) => chest == null ||
        // !CanCraftFromChest(chest, whoAmI))` (`:310`): a locked chest, or one
        // another player is browsing, never counts as a craft source.
        let chest_ids: Vec<usize> = req
            .chests
            .iter()
            .filter_map(|c| usize::try_from(*c).ok())
            .filter(|i| *i < self.world_chests.len())
            .filter(|i| self.world_chests[*i].tile != crate::chest::removed_tile())
            .filter(|i| self.can_craft_from_chest(*i, from))
            .collect();
        // A09-0154 — `Recipe.cs:21-23`: `IsRecipeGroup` is `id >=
        // FakeItemIdOffset` and `RecipeGroup` is the Dictionary lookup
        // `recipeGroups[id - FakeItemIdOffset]`; an out-of-range key throws
        // in C# (handler aborted, nothing consumed). Never narrow via
        // `as u16`: `1_065_536` would alias group 0 (Birds).
        let requirements: Vec<crate::craft::Requirement> = req
            .items
            .iter()
            .map(|(id, stack)| {
                if *id >= FAKE_ITEM_ID_OFFSET {
                    let off = id.checked_sub(FAKE_ITEM_ID_OFFSET)?;
                    let group = u16::try_from(off)
                        .ok()
                        .filter(|g| crate::craft::group(*g).is_some())?;
                    Some(crate::craft::Requirement {
                        item: 0,
                        stack: *stack,
                        group,
                    })
                } else {
                    // A non-group entry outside the u16 item-id space can
                    // never match any item type (`:38-41`), not alias to 0.
                    let item = u16::try_from(*id).ok()?;
                    Some(crate::craft::Requirement {
                        item,
                        stack: *stack,
                        group: crate::craft::NO_GROUP,
                    })
                }
            })
            .collect::<Option<Vec<_>>>()?;
        // `:310` — every requirement must be satisfiable before consuming.
        for r in &requirements {
            let have: u32 = chest_ids
                .iter()
                .flat_map(|i| self.world_chests[*i].slots.iter())
                .filter(|s| s.count > 0 && r.matches(s.kind))
                .map(|s| s.count)
                .sum();
            if have < r.stack {
                return None;
            }
        }
        // `:315-318` — consume from the named chests in order.
        let mut updates = Vec::new();
        for r in &requirements {
            let mut left = r.stack;
            for &ci in &chest_ids {
                let max_items = self.world_chests[ci].max_items;
                for si in 0..max_items {
                    if left == 0 {
                        break;
                    }
                    let slots = &mut self.world_chests[ci].slots;
                    if si >= slots.len() {
                        continue;
                    }
                    if slots[si].count == 0 || !r.matches(slots[si].kind) {
                        continue;
                    }
                    let take = left.min(slots[si].count);
                    slots[si].count -= take;
                    left -= take;
                    if slots[si].count == 0 {
                        slots[si] = crate::item::EMPTY_SLOT;
                    }
                    let item = self.world_chests[ci].slots[si];
                    updates.push(net::ChestItem {
                        chest: ci as i16,
                        slot: si as u8,
                        stack: item.count.min(i16::MAX as u32) as i16,
                        prefix: item.prefix.min(255) as u8,
                        kind: item.kind as i16,
                    });
                }
            }
        }
        Some(updates)
    }

    /// `CraftingRequests.CanCraftFromChest` (`:294-306`): a locked chest, or
    /// one a player other than the requester is browsing
    /// (`Chest.UsingChest(chest.index) >= 0 && != whoAmI`), is not a source.
    fn can_craft_from_chest(&self, idx: usize, who: u32) -> bool {
        let Some(chest) = self.world_chests.get(idx) else {
            return false;
        };
        // `Chest.IsLocked(chest.x, chest.y)` (`Chest.cs:301-313`).
        if crate::chest::is_locked(&self.world, chest.tile.0, chest.tile.1) {
            return false;
        }
        // `Chest.UsingChest` (`Chest.cs:498-509`) collapses to the local
        // player's slot (`local_id`) plus every peer's `chest` snapshot.
        if who != self.local_id
            && self
                .player
                .as_ref()
                .is_some_and(|p| p.chest == idx as i32)
        {
            return false;
        }
        !self
            .remote_players
            .iter()
            .any(|(id, p)| *id != who && p.chest == Some(idx as i16))
    }

    /// `BannerSystem.NetBannersModule.WriteFullState` (`BannerSystem.cs:24-30`
    /// + `Save` `:172-186`) — the dense 293-entry kill/claimable arrays the
    /// join bundle sends (`MessageBuffer.cs:866`). R-L7-5.
    pub(crate) fn banner_full_state(&self) -> BannerMessage {
        let max = crate::banners::MAX_BANNER_TYPES as usize;
        let mut kill_counts = vec![0i32; max];
        for (banner, kills) in self.banners.pairs() {
            if let Ok(i) = usize::try_from(banner) {
                if i < kill_counts.len() {
                    kill_counts[i] = kills;
                }
            }
        }
        let mut claimable = vec![0u16; max];
        for (banner, count) in self.banners.claimable_pairs() {
            if let Ok(i) = usize::try_from(banner) {
                if i < claimable.len() {
                    claimable[i] = count;
                }
            }
        }
        BannerMessage::FullState {
            kill_counts,
            claimable,
        }
    }

    /// The `AmbienceCtx` the client-side spawn needs — the same construction
    /// as the frame's ambience update (`app/frame.rs`'s builder).
    pub(crate) fn ambience_ctx(&self) -> AmbienceCtx<'_> {
        AmbienceCtx {
            world: &self.world,
            day_time: self.world.day_time,
            eclipse: self.world.eclipse,
            blood_moon: self.world.blood_moon,
            pumpkin_moon: self.world.pumpkin_moon,
            snow_moon: self.world.snow_moon,
            hard_mode: self.world.hard_mode,
            // g67b IsItRaining fix: `AmbienceServer.cs:32/:50` read
            // `Main.IsItRaining` = `cloudAlpha > 0`, not the event flag.
            is_raining: self.rain.is_it_raining(),
            is_storming: self.wind.storming,
            happy_windy_day: self.wind.happy_windy_day,
            too_windy_for_butterflies: self.wind.too_windy_for_butterflies(),
            butterfly_chance: self.world.butterfly_chance,
            wind: self.wind.speed_current,
            zone_desert: self.scene_metrics.zone_desert,
            zone_hallow: self.scene_metrics.zone_hallow,
            zone_beach: self.scene_metrics.zone_beach,
            zone_corrupt: self.scene_metrics.zone_corrupt,
            zone_crimson: self.scene_metrics.zone_crimson,
            zone_jungle: self.scene_metrics.zone_jungle,
            player_center: self.player.as_ref().map_or(self.camera, |p| {
                Vec2::new(p.x + player::WIDTH * 0.5, p.y + player::HEIGHT * 0.5)
            }),
            // `Main.Camera.Center` (`Graphics/Camera.cs:50`) — the
            // `SetPositionInWorldBasedOnScreenSpace` anchor (`AmbientSky.cs:47-48`).
            camera_center: self.camera,
            player_y: self.player.as_ref().map_or(self.camera.y, |p| p.y),
            // `Main.dayRate` (`Main.UpdateTimeRate`, `Main.cs:6482-6508`):
            // the bare `World::day_rate()` misses the `ModifyTimeRate` slider
            // and `FreezeTime`; fold them like the frame builder
            // (`app/frame/world.rs`'s `weather_day_rate(self)`).
            day_rate: crate::world_sim::weather::weather_day_rate(self),
            // The scheduling player's `whoAmI` (`NetAmbienceModule.cs:13`).
            player_id: self.local_id as u8,
            // `AnActiveSkyConflictsWithAmbience` (`AmbientSky.cs:1362-1369`,
            // A09-0039).
            ambience_conflict: self.event_skies.conflicts_with_ambience(),
        }
    }

    /// The `154 Ping` RTT machine (`Net/Ping.cs:24-35`): `net_ping_at` is the
    /// stopwatch's restart point, `net_ping_waiting` the
    /// `_waitingForResponse` flag and `net_rtt_ms` the `CurrentPing`
    /// accumulator (it only ever grows inside one round trip).
    pub(crate) fn net_ping_tick(&mut self) {
        if !matches!(self.net, NetRole::Client(_)) {
            return;
        }
        let Some(sent) = self.net_ping_at else {
            return;
        };
        let elapsed = sent.elapsed();
        if self.net_ping_waiting {
            // `Ping.CurrentPing = Math.Max(CurrentPing, elapsedMs)` (`:27`).
            let ms = elapsed.as_millis() as u32;
            self.net_rtt_ms = self.net_rtt_ms.max(ms);
            return;
        }
        // `else if (_stopwatch.ElapsedMilliseconds >= 250)` (`:29-34`).
        if elapsed.as_millis() < 250 {
            return;
        }
        self.net_ping_at = Some(Instant::now());
        self.net_ping_waiting = true;
        if let NetRole::Client(client) = &self.net {
            client.send(&C2s::Ping);
        }
    }

    /// `Ping.PingRecieved` (`Net/Ping.cs:37-48`): the round trip lands.
    pub(crate) fn ping_received(&mut self) {
        if let Some(sent) = self.net_ping_at {
            self.net_rtt_ms = sent.elapsed().as_millis() as u32;
        }
        self.net_ping_waiting = false;
    }

    /// The host's ambience broadcast: every entity the host has spawned and
    /// not yet relayed goes out as one `NetAmbienceModule`
    /// (`AmbienceServer.SpawnForPlayer`'s `BroadcastOrLoopback`,
    /// `AmbienceServer.cs:199-202`), carrying the spawning player's `whoAmI`
    /// (`NetAmbienceModule.SerializeSkyEntitySpawn`, `NetAmbienceModule.cs:11-
    /// 18`).
    pub(crate) fn take_unsent_ambience(&mut self) -> Vec<(SkyEntityType, i32, u8)> {
        let mut out = Vec::new();
        for e in &mut self.ambience.entities {
            if e.net_sent {
                continue;
            }
            e.net_sent = true;
            out.push((sky_kind_to_type(e.kind), e.net_seed, e.net_player));
        }
        out
    }

    /// A09-0314 — `AmbienceServer.SpawnForPlayer` → `NetManager.BroadcastOrLoopback`
    /// (`AmbienceServer.cs:199-202`, `NetManager.cs:99-104,176-187`): the
    /// `NetAmbienceModule` for a freshly constructed sky entity leaves the
    /// socket in the frame it is constructed (`ambience_spawn_drain`), not on
    /// the 10 Hz `net_timer` tick. Non-host roles only consume their flags.
    pub(crate) fn flush_ambience_spawns(&mut self) {
        let spawns = self.take_unsent_ambience();
        if spawns.is_empty() {
            return;
        }
        let crate::app::NetRole::Host(server) = &self.net else {
            return;
        };
        for (ty, seed, player) in spawns {
            let body = AmbienceSpawn {
                player,
                seed,
                kind: sky_entity_type_byte(ty),
            }
            .encode();
            server.broadcast(&crate::net::S2c::NetModule {
                module: module_id::AMBIENCE,
                body,
            });
        }
    }

    /// `ChatHelper.DisplayMessage`'s `Main.player[author].name` (`:88`) on a
    /// client: the local player's own name, else the peer snapshot's, else a
    /// slot fallback (the client has no server-side slot table).
    fn author_name(&self, author: u8) -> String {
        if author as u32 == self.local_id {
            self.player_name.clone()
        } else {
            self.remote_players
                .get(&(author as u32))
                .map(|p| p.name.clone())
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| format!("Player {author}"))
        }
    }

    /// The client's chat submit (`ChatHelper.SendChatMessageFromClient`):
    /// the message rides the module instead of executing locally.
    pub(crate) fn send_chat_message(&self, command: &str, text: &str) {
        if !matches!(self.net, NetRole::Client(_)) {
            return;
        }
        if let NetRole::Client(client) = &self.net {
            client.send(&C2s::NetModule {
                module: module_id::TEXT,
                body: ChatMessage {
                    command: command.to_string(),
                    text: text.to_string(),
                }
                .encode(),
            });
        }
    }
}

/// A tiny encode helper: the bodies above build a frame-less byte string, so
/// the module writer opens at offset 0 (the envelope is added by the
/// transport) and the body is the frame minus its 3-byte header.
pub(crate) trait ModuleBody {
    fn encode(&self) -> Vec<u8>;
}

/// Strips the 3-byte frame header (`[u16 len][u8 id]`) off a module writer.
/// Module packets are `NetPacket`s with the 5-byte `82` header
/// (`[u16 len][u8 82][u16 id]`) built with the default `maxSize = 65530`
/// (`NetModule.cs:9-13`, `NetPacket.cs:19-29`): an overlong body throws in
/// `ShrinkToFit` (`NetPacket.cs:41-48`) inside `NetManager.SendData`
/// (`NetManager.cs:182`), so nothing reaches the wire in C#. The port drops
/// the oversize frame instead of throwing (deliberate deviation,
/// `docs/ANALYSIS.md`): [`net::NetWriter::finish`] returns an EMPTY `Vec`
/// over `MAX_PACKET`, and a body over `MAX_PACKET - 5` (65530) would overflow
/// the envelope's 5-byte header — both become an empty body that the
/// `C2s::encode`/`S2c::encode` `NetModule` arms drop as an empty frame
/// (`net::write_frame`). Slicing `[3..]` unconditionally would panic
/// (AUDIT a18-281).
fn module_body(w: net::NetWriter) -> Vec<u8> {
    let frame = w.finish();
    if frame.len() < 3 || frame.len() - 3 > net::MAX_PACKET - 5 {
        Vec::new()
    } else {
        frame[3..].to_vec()
    }
}

impl ModuleBody for ChatMessage {
    fn encode(&self) -> Vec<u8> {
        module_body(self.write_to(net::NetWriter::open(0)))
    }
}

impl ModuleBody for ServerMessage {
    fn encode(&self) -> Vec<u8> {
        module_body(self.write_to(net::NetWriter::open(0)))
    }
}

impl ModuleBody for Ping {
    fn encode(&self) -> Vec<u8> {
        module_body(self.write_to(net::NetWriter::open(0)))
    }
}

impl ModuleBody for AmbienceSpawn {
    fn encode(&self) -> Vec<u8> {
        module_body(self.write_to(net::NetWriter::open(0)))
    }
}

impl ModuleBody for Particles {
    fn encode(&self) -> Vec<u8> {
        module_body(self.write_to(net::NetWriter::open(0)))
    }
}

impl ModuleBody for BestiaryKill {
    fn encode(&self) -> Vec<u8> {
        module_body(self.write_to(net::NetWriter::open(0)))
    }
}

impl ModuleBody for BannerMessage {
    fn encode(&self) -> Vec<u8> {
        module_body(self.write_to(net::NetWriter::open(0)))
    }
}

impl ModuleBody for CraftingRequest {
    fn encode(&self) -> Vec<u8> {
        module_body(self.write_to(net::NetWriter::open(0)))
    }
}

impl ModuleBody for CraftingResponse {
    fn encode(&self) -> Vec<u8> {
        module_body(self.write_to(net::NetWriter::open(0)))
    }
}

impl ModuleBody for LeashedMessage {
    fn encode(&self) -> Vec<u8> {
        module_body(self.write_to(net::NetWriter::open(0)))
    }
}

impl ModuleBody for UnbreakableWall {
    fn encode(&self) -> Vec<u8> {
        module_body(self.write_to(net::NetWriter::open(0)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_ids_match_the_csharp_registration_order() {
        // `NetworkInitializer.cs:11-25`.
        assert_eq!(module_id::LIQUID, 0);
        assert_eq!(module_id::TEXT, 1);
        assert_eq!(module_id::BESTIARY, 4);
        assert_eq!(module_id::CREATIVE_PERMISSIONS, 10);
        assert_eq!(module_id::BANNERS, 11);
        assert_eq!(module_id::CRAFTING_REQUESTS, 12);
        assert_eq!(module_id::LEASHED_ENTITY, 13);
        assert_eq!(module_id::UNBREAKABLE_WALL, 14);
    }

    /// AUDIT a18-266 — the bodies are pinned to the C# wire bytes, not just
    /// self-round-tripped: `BinaryWriter` little-endian primitives, `bool` =
    /// one byte (`BannerSystem.cs:24-67`, `Save` `:172-186`).
    #[test]
    fn banner_bodies_round_trip() {
        let cases: [(BannerMessage, Vec<u8>); 5] = [
            (
                BannerMessage::FullState {
                    kill_counts: vec![1, 2, 50],
                    claimable: vec![0, 3],
                },
                // `Write((byte)0)`, `Save`: (short)3 + 3×(int), (short)2 +
                // 2×(ushort).
                vec![
                    0, 3, 0, 1, 0, 0, 0, 2, 0, 0, 0, 50, 0, 0, 0, 2, 0, 0, 0, 3, 0,
                ],
            ),
            (
                BannerMessage::KillCount {
                    banner: 7,
                    count: 42,
                },
                // `Write((byte)1)`, (short)7, (int)42.
                vec![1, 7, 0, 42, 0, 0, 0],
            ),
            (
                BannerMessage::ClaimCount {
                    banner: 7,
                    count: 2,
                },
                // `Write((byte)2)`, (short)7, (ushort)2.
                vec![2, 7, 0, 2, 0],
            ),
            (
                BannerMessage::ClaimRequest {
                    banner: 7,
                    amount: 1,
                },
                // `Write((byte)3)`, (short)7, (ushort)1.
                vec![3, 7, 0, 1, 0],
            ),
            (
                BannerMessage::ClaimResponse {
                    banner: 7,
                    amount: 1,
                    granted: true,
                },
                // `Write((byte)4)`, (short)7, (ushort)1, bool true = 1.
                vec![4, 7, 0, 1, 0, 1],
            ),
        ];
        for (msg, expected) in cases {
            let body = msg.encode();
            assert_eq!(body, expected, "C# wire bytes for {msg:?}");
            let back = BannerMessage::read_from(&mut net::NetReader::new(&body))
                .expect("banner body");
            assert_eq!(back, msg);
        }
    }

    #[test]
    fn crafting_bodies_round_trip() {
        let req = CraftingRequest {
            items: vec![(22, 1), (704, 3)],
            chests: vec![0, 4],
        };
        let body = req.encode();
        // `WriteRequest` (`CraftingRequests.cs:29-43`): 7-bit count 2,
        // (int)22 + 7-bit 1, (int)704 = C0 02 00 00 + 7-bit 3, 7-bit chest
        // count 2, 7-bit 0, 7-bit 4.
        assert_eq!(
            body,
            vec![2, 22, 0, 0, 0, 1, 0xC0, 0x02, 0, 0, 3, 2, 0, 4]
        );
        assert_eq!(
            CraftingRequest::read_from(&mut net::NetReader::new(&body)),
            Some(req)
        );
        for granted in [false, true] {
            let body = CraftingResponse(granted).encode();
            // `WriteResponse` (`:45-50`): one `Write(bool)` byte.
            assert_eq!(body, vec![u8::from(granted)]);
            assert_eq!(
                CraftingResponse::read_from(&mut net::NetReader::new(&body)),
                Some(CraftingResponse(granted))
            );
        }
    }

    #[test]
    fn leashed_bodies_round_trip() {
        let cases: [(LeashedMessage, Vec<u8>); 3] = [
            // `Remove` (`LeashedEntity.cs:48-54`): byte 0 + 7-bit slot.
            (LeashedMessage::Remove { slot: 3 }, vec![0, 3]),
            // `Sync(full: true)` (`:56-74`): byte 1, 7-bit slot, 7-bit kind,
            // Point16 (int16, int16), then the raw NetSend payload.
            (
                LeashedMessage::FullSync {
                    slot: 3,
                    kind: 2,
                    anchor_x: 10,
                    anchor_y: -4,
                    payload: vec![1, 2, 3],
                },
                vec![1, 3, 2, 10, 0, 0xFC, 0xFF, 1, 2, 3],
            ),
            // `Sync(full: false)`: byte 2, 7-bit slot, 7-bit kind, payload.
            (
                LeashedMessage::PartialSync {
                    slot: 3,
                    kind: 2,
                    payload: vec![9],
                },
                vec![2, 3, 2, 9],
            ),
        ];
        for (msg, expected) in cases {
            let body = msg.encode();
            assert_eq!(body, expected, "C# wire bytes for {msg:?}");
            let back = LeashedMessage::read_from(&mut net::NetReader::new(&body))
                .expect("leashed body");
            assert_eq!(back, msg);
        }
    }

    #[test]
    fn unbreakable_wall_body_round_trips() {
        let msg = UnbreakableWall {
            player: 4,
            inside: true,
        };
        let body = msg.encode();
        // `BroadcastChange` (`UnbreakableWallScan.cs:22-27`): (byte)whoAmI,
        // bool inside = 1.
        assert_eq!(body, vec![4, 1]);
        assert_eq!(
            UnbreakableWall::read_from(&mut net::NetReader::new(&body)),
            Some(msg)
        );
    }

    /// AUDIT a18-189 — `SerializeKillCount` writes the 7-bit count;
    /// `SerializeSight` / `SerializeChat` (`NetBestiaryModule.cs:25-39`) write
    /// only the kind byte + (short)net id. The reader (`:47-71`) matches.
    #[test]
    fn bestiary_bodies_match_serialize_kill_sight_chat() {
        let kill = BestiaryKill {
            kind: 0,
            npc_net_id: 42,
            kill_count: 300,
        };
        let body = kill.encode();
        // byte 0, (short)42 = 2A 00, 7-bit 300 = AC 02.
        assert_eq!(body, vec![0, 42, 0, 0xAC, 0x02]);
        assert_eq!(
            BestiaryKill::read_from(&mut net::NetReader::new(&body)),
            Some(kill)
        );
        for (kind, expected) in [
            (1u8, vec![1, 42, 0]),
            (2u8, vec![2, 42, 0]),
        ] {
            let msg = BestiaryKill {
                kind,
                npc_net_id: 42,
                kill_count: 0,
            };
            let body = msg.encode();
            assert_eq!(body, expected, "kind {kind}: no 7-bit count on the wire");
            assert_eq!(
                BestiaryKill::read_from(&mut net::NetReader::new(&body)),
                Some(msg)
            );
        }
    }

    /// AUDIT a18-266 — fixed C# byte vectors for the remaining module bodies
    /// (`ChatMessage.cs:29-37`, `NetTextModule.cs:24-31`,
    /// `NetPingModule.cs:9-14`, `NetAmbienceModule.cs:10-16`,
    /// `NetParticlesModule.cs:9-15` + `ParticleOrchestraSettings.cs:18-25`).
    #[test]
    fn module_bodies_match_the_csharp_wire_vectors() {
        assert_eq!(
            ChatMessage {
                command: "Say".into(),
                text: "hi".into(),
            }
            .encode(),
            vec![3, b'S', b'a', b'y', 2, b'h', b'i'],
            "ChatCommandId string + Text string"
        );
        assert_eq!(
            ServerMessage {
                author: 7,
                text: "hi".into(),
                color: net::Rgb(1, 2, 3),
            }
            .encode(),
            vec![7, 0, 2, b'h', b'i', 1, 2, 3],
            "author, NetworkText Literal (0 + string), RGB"
        );
        assert_eq!(
            Ping { x: 1.5, y: -2.25 }.encode(),
            vec![0, 0, 0xC0, 0x3F, 0, 0, 0x10, 0xC0],
            "WriteVector2 x/y f32 LE"
        );
        assert_eq!(
            AmbienceSpawn {
                player: 2,
                seed: -1,
                kind: 5,
            }
            .encode(),
            vec![2, 0xFF, 0xFF, 0xFF, 0xFF, 5],
            "(byte)player, (int)seed, (byte)type"
        );
        assert_eq!(
            Particles {
                kind: 3,
                x: 1.0,
                y: 2.0,
                vx: 0.5,
                vy: -0.5,
                info: 42,
                invoker: 9,
            }
            .encode(),
            vec![
                3, 0, 0, 0x80, 0x3F, 0, 0, 0, 0x40, 0, 0, 0, 0x3F, 0, 0, 0, 0xBF, 42, 0,
                0, 0, 9,
            ],
            "(byte)type, PositionInWorld, MovementVector, (int)info, (byte)invoker"
        );
    }

    /// AUDIT a18-281 / p01331 — module packets are C# `NetPacket`s with the
    /// 5-byte `82` header and the default `maxSize = 65530` (`NetModule.cs:9-
    /// 13`, `NetPacket.cs:19-29`): an overlong body throws in `ShrinkToFit`
    /// (`NetPacket.cs:41-48`) inside `NetManager.SendData` (`NetManager.cs:182`)
    /// and nothing reaches the wire. The port drops it instead: `module_body`
    /// caps the body at `MAX_PACKET - 5` (65530) and an empty body emits no
    /// `NetModule` envelope frame at all.
    #[test]
    fn module_body_encode_drops_an_oversize_frame_without_panicking() {
        let body_limit = net::MAX_PACKET - 5;
        let full_sync = |payload: usize| LeashedMessage::FullSync {
            slot: 1,
            kind: 1,
            anchor_x: 0,
            anchor_y: 0,
            payload: vec![0u8; payload],
        };
        // The body is its 7-byte header plus the raw payload: 65530 is the
        // largest body that fits the envelope, 65531 is dropped.
        assert_eq!(full_sync(body_limit - 7).encode().len(), body_limit);
        assert!(
            full_sync(body_limit - 6).encode().is_empty(),
            "a 65531-byte body overflows the 5-byte envelope and is dropped"
        );
        let big = full_sync(net::MAX_PACKET + 64);
        assert!(big.encode().is_empty(), "the oversize module frame is dropped");
        let big_text = ChatMessage {
            command: "Say".into(),
            text: "x".repeat(net::MAX_PACKET + 64),
        };
        assert!(big_text.encode().is_empty(), "the oversize chat frame is dropped");
        // A dropped (empty) body produces NO envelope frame on either wire.
        assert!(
            C2s::NetModule {
                module: module_id::TEXT,
                body: Vec::new(),
            }
            .encode()
            .is_empty(),
            "an empty module body sends no C2s frame"
        );
        assert!(
            S2c::NetModule {
                module: module_id::TEXT,
                body: Vec::new(),
            }
            .encode()
            .is_empty(),
            "an empty module body sends no S2c frame"
        );
    }

    use crate::ui::save_list::{PlayerEntry, WorldEntry};

    /// A loopback server with `n` raw `net::Client` peers in-world (slots
    /// `1..=n` in connect order with the broadcast latch open) plus their
    /// decoded frames. Each connect is accepted before the next one starts so
    /// `clients[i]` is slot `ids[i]`.
    fn server_with_clients(n: usize) -> (net::Server, Vec<net::Client>, Vec<u32>) {
        let server = net::Server::start(0, String::new()).expect("server");
        let addr = server.addr().to_string();
        let mut clients = Vec::new();
        for expected in 1..=n {
            clients.push(net::Client::connect(&addr).expect("connect"));
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
            while server.client_count() < expected
                && std::time::Instant::now() < deadline
            {
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            assert_eq!(server.client_count(), expected, "peer {expected} connected");
        }
        let ids = server.slot_ids();
        let mut sorted = ids.clone();
        sorted.sort_unstable();
        assert_eq!(
            sorted,
            (1..=n as u32).collect::<Vec<_>>(),
            "fresh slots are 1..=n in accept order"
        );
        for (i, &id) in sorted.iter().enumerate() {
            server.set_slot_name(id, format!("client{}", i + 1));
            server.set_state(id, net::slot_state::IN_WORLD);
        }
        (server, clients, sorted)
    }

    fn host_app() -> App {
        crate::app::flow::front_flow_tests::flow_app(
            None,
            Vec::<PlayerEntry>::new(),
            Vec::<WorldEntry>::new(),
        )
    }

    fn drain_text_frames(client: &net::Client, wait: std::time::Duration) -> Vec<ServerMessage> {
        let mut out = Vec::new();
        let deadline = std::time::Instant::now() + wait;
        loop {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            if left.is_zero() {
                return out;
            }
            match client.events.recv_timeout(left) {
                Ok(net::ClientEvent::Frame(S2c::NetModule { module, body }))
                    if module == module_id::TEXT =>
                {
                    if let Some(sm) = ServerMessage::read_from(&mut net::NetReader::new(&body)) {
                        out.push(sm);
                    }
                }
                Ok(_) => {}
                Err(_) => return out,
            }
        }
    }

    fn drain_ping_frames(client: &net::Client, wait: std::time::Duration) -> Vec<Ping> {
        let mut out = Vec::new();
        let deadline = std::time::Instant::now() + wait;
        loop {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            if left.is_zero() {
                return out;
            }
            match client.events.recv_timeout(left) {
                Ok(net::ClientEvent::Frame(S2c::NetModule { module, body }))
                    if module == module_id::PING =>
                {
                    if let Some(p) = Ping::read_from(&mut net::NetReader::new(&body)) {
                        out.push(p);
                    }
                }
                Ok(_) => {}
                Err(_) => return out,
            }
        }
    }

    /// AUDIT a18-081 / a18-194 / a18-265 — the host chat-command relay:
    /// - the command runs into a scratch monitor, so the host's 500-line
    ///   `RemadeChatMonitor` cap cannot swallow the relayed lines;
    /// - targeted replies (`/playing` -> `SendChatMessageToClient`,
    ///   `ChatHelper.cs:28-44`) go only to the requester and never enter the
    ///   host's own chat log;
    /// - an unknown command id falls back to `_defaultCommand` = `Say`
    ///   (`ChatCommandProcessor.cs:106`), broadcast AS the sender
    ///   (`SayChatCommand.cs:11`) in its `Player.ChatColor()`.
    #[test]
    fn host_command_relay_uses_a_scratch_log_targeted_replies_and_authors_default_say() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let (server, clients, ids) = server_with_clients(2);
        let (from, _other) = (ids[0], ids[1]);
        let mut host = host_app();
        // Fill the host's log to the 500-line cap.
        for _ in 0..500 {
            host.chat.new_text("old line", [255, 255, 255]);
        }
        let send = |host: &mut App, command: &str, text: &str| {
            host.host_module(
                &server,
                from,
                module_id::TEXT,
                &ChatMessage {
                    command: command.into(),
                    text: text.into(),
                }
                .encode(),
            );
        };
        // 1. A broadcast command (Roll) relays with the full host log.
        send(&mut host, "Roll", "");
        let to_peer = drain_text_frames(&clients[1], std::time::Duration::from_millis(500));
        let roll = to_peer
            .iter()
            .find(|m| m.text.contains("rolls a"))
            .expect("the roll reached the other client despite the 500-line cap");
        assert_eq!(roll.author, 255, "BroadcastChatMessage default author");
        assert_eq!(
            roll.color,
            net::Rgb(255, 240, 20),
            "ChatColors.ServerMessage"
        );
        assert!(
            host.chat.messages[0].text.contains("rolls a"),
            "the host's own log shows the broadcast line"
        );
        // 2. Playing is targeted (`SendChatMessageToClient`): only the
        // requester gets it, the host log stays untouched.
        let host_len_before = host.chat.messages.len();
        send(&mut host, "Playing", "");
        let to_from = drain_text_frames(&clients[0], std::time::Duration::from_millis(500));
        let playing = to_from
            .iter()
            .find(|m| m.text == "client1, client2")
            .expect("the targeted reply reached the requester lists every active slot");
        assert_eq!(playing.author, 255);
        assert!(
            drain_text_frames(&clients[1], std::time::Duration::from_millis(150)).is_empty(),
            "the other client got no targeted reply"
        );
        assert!(
            !host
                .chat
                .messages
                .iter()
                .any(|m| {
                    m.original.contains("client1, client2")
                        || m.text.contains("client1, client2")
                }),
            "the targeted reply must not enter the host's own chat log"
        );
        assert_eq!(
            host.chat.messages.len(),
            host_len_before,
            "the host log did not grow"
        );
        // 3. An unknown command id -> default Say, sent AS the sender in the
        // sender's ChatColor (mediumcore = Main.mcColor (255,153,0),
        // `Player.cs:35074-35082`).
        host.remote_players.entry(from).or_default().difficulty = 1;
        send(&mut host, "NoSuchCommand", "hi there");
        let to_peer = drain_text_frames(&clients[1], std::time::Duration::from_millis(500));
        let say = to_peer
            .iter()
            .find(|m| m.text == "hi there")
            .expect("the default Say reached the peer");
        assert_eq!(say.author, from as u8, "SayChatCommand broadcasts AS the client");
        assert_eq!(
            say.color,
            net::Rgb(255, 153, 0),
            "Player.ChatColor() for difficulty 1"
        );
        assert!(
            host.chat.messages[0].text.contains("<client1> hi there"),
            "the host shows the name-tag line: {}",
            host.chat.messages[0].text
        );
    }

    /// AUDIT a18-080 — `NetPingModule.Deserialize` relays on a server
    /// (`Main.dedServ`, Host&Play included — `Main.cs:5479`, `NetPingModule.cs:
    /// 19-22`), so a listen host with a local player relays a client's ping
    /// to the other clients AND adds it to its own map pool (the host's
    /// client receives the broadcast, `:25`). The host's own `TriggerPing`
    /// outbox is broadcast to every client (`send_module` host arm,
    /// `Main.cs:58146-58156`).
    #[test]
    fn listen_host_relays_client_pings_and_broadcasts_its_own() {
        let (server, clients, ids) = server_with_clients(2);
        let (from, _other) = (ids[0], ids[1]);
        let mut host = host_app();
        let spawn_world = tr_core::World::new("ping".into(), 64, 800);
        host.player = Some(crate::player::Player::spawn(&spawn_world));
        host.map = Some(crate::map::WorldMap::new(&host.world));
        host.host_module(
            &server,
            from,
            module_id::PING,
            &Ping { x: 120.0, y: 45.0 }.encode(),
        );
        let relayed = drain_ping_frames(&clients[1], std::time::Duration::from_millis(500));
        assert_eq!(relayed.len(), 1, "relayed to the other client");
        assert_eq!((relayed[0].x, relayed[0].y), (120.0, 45.0));
        assert!(
            drain_ping_frames(&clients[0], std::time::Duration::from_millis(150)).is_empty(),
            "not echoed to the sender"
        );
        let map = host.map.as_ref().expect("host map");
        assert_eq!(map.pings.len(), 1, "the host's own pool took the marker");
        assert_eq!(map.pings[0].0, [120.0, 45.0]);
        // The host's own ping outbox path: `send_module` broadcasts on Host.
        host.net = NetRole::Host(server);
        host.send_module(module_id::PING, &Ping { x: 7.0, y: 8.0 }.encode());
        for client in &clients {
            let got = drain_ping_frames(client, std::time::Duration::from_millis(500));
            assert_eq!(got.len(), 1, "the host's ping reaches every client");
            assert_eq!((got[0].x, got[0].y), (7.0, 8.0));
        }
    }

    /// `NetTextModule.DeserializeAsClient` (`NetTextModule.cs:33-40`): the
    /// `NetworkText` is deserialized (resolved) and displayed; a keyed body
    /// arrives as its localized string, not the raw key (AUDIT a18-012).
    #[test]
    fn server_message_resolves_keyed_and_formattable_network_text() {
        let color = net::Rgb(1, 2, 3);
        // `Mode.LocalizationKey` (`NetworkText.cs:8-13`): the key resolves
        // through `Language.GetTextValue` (`:158-166`).
        let body = net::NetWriter::open(0)
            .u8(7)
            .u8(2)
            .str("LegacyMultiplayer.10")
            .u8(0)
            .rgb(color)
            .finish()[3..]
            .to_vec();
        let back = ServerMessage::read_from(&mut net::NetReader::new(&body)).expect("keyed");
        assert_eq!(back.author, 7);
        assert_eq!(back.text, crate::lang::text("LegacyMultiplayer.10"));
        assert_eq!(back.color, color);
        // `Mode.Formattable` (`:143-151`): `string.Format` with the substitution.
        let body = net::NetWriter::open(0)
            .u8(255)
            .u8(1)
            .str("{0} was slain...")
            .u8(1)
            .u8(0) // nested Literal substitution
            .str("Belsin")
            .rgb(color)
            .finish()[3..]
            .to_vec();
        let back = ServerMessage::read_from(&mut net::NetReader::new(&body)).expect("formattable");
        assert_eq!(back.text, "Belsin was slain...");
    }

    /// AUDIT 4 / p00118 — untrusted 7-bit counts never pre-allocate: a 5-byte
    /// `0xFFFFFFFF` count returns `None` without a huge allocation (C#
    /// `new List<T>(-1)` throws a catchable exception, `CraftingRequests.cs:53-60`).
    #[test]
    fn crafting_request_rejects_huge_wire_counts_without_preallocating() {
        let body = vec![0xFF, 0xFF, 0xFF, 0xFF, 0x0F];
        assert_eq!(
            CraftingRequest::read_from(&mut net::NetReader::new(&body)),
            None
        );
        // 0 items, then a huge chest count with no bytes left for a chest.
        let body = vec![0, 0xFF, 0xFF, 0xFF, 0xFF, 0x0F];
        assert_eq!(
            CraftingRequest::read_from(&mut net::NetReader::new(&body)),
            None
        );
    }

    /// AUDIT 4 / p00118 — `PartyChatCommand.SendNoTeamError`
    /// (`PartyChatCommand.cs:41`) sends `Lang.mp[10].ToNetworkText()` =
    /// `NetworkText.FromKey("LegacyMultiplayer.10")`: mode 2, key, 0
    /// substitutions (`NetworkText.cs:65-70`), not a literal.
    #[test]
    fn keyed_server_message_writes_localization_key_mode() {
        let color = net::Rgb(255, 240, 20);
        let body = ServerMessage::keyed_body(255, "LegacyMultiplayer.10", color);
        let mut expected = vec![255, 2, 20];
        expected.extend_from_slice(b"LegacyMultiplayer.10");
        expected.extend_from_slice(&[0, 255, 240, 20]);
        assert_eq!(body, expected);
        let back = ServerMessage::read_from(&mut net::NetReader::new(&body)).expect("keyed");
        assert_eq!(back.author, 255);
        assert_eq!(back.text, crate::lang::text("LegacyMultiplayer.10"));
        assert_eq!(back.color, color);
    }

    /// AUDIT 4 / p00118 (c3556) — the host command relay serializes the
    /// command's `NetworkText` instead of a Literal (`NetTextModule.cs:24-31`,
    /// `NetworkText.Serialize` `:65-82`): `/roll` is
    /// `FromFormattable("*{0} {1} {2}", name, Lang.mp[9].ToNetworkText(), num)`
    /// (`RollCommand.cs:14`), `/death` is
    /// `FromKey("LegacyMultiplayer.23"/"25", name, deaths)` (`DeathCommand.cs:
    /// 13-18`), `/help` is the Formattable template with one `FromKey`
    /// `ChatCommandDescription.*` substitution per row (`HelpCommand.cs:40-54`).
    #[test]
    fn host_command_relay_keeps_the_network_text_mode_keys_and_substitutions() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let (server, clients, ids) = server_with_clients(1);
        let from = ids[0];
        let mut host = host_app();
        let send = |host: &mut App, command: &str| {
            host.host_module(
                &server,
                from,
                module_id::TEXT,
                &ChatMessage {
                    command: command.into(),
                    text: String::new(),
                }
                .encode(),
            );
        };
        let recv_body = |client: &net::Client| -> Vec<u8> {
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
            loop {
                let left = deadline.saturating_duration_since(std::time::Instant::now());
                match client.events.recv_timeout(left) {
                    Ok(net::ClientEvent::Frame(S2c::NetModule { module, body }))
                        if module == module_id::TEXT =>
                    {
                        return body;
                    }
                    Ok(_) => {}
                    Err(_) => panic!("no TEXT frame"),
                }
            }
        };
        let contains = |hay: &[u8], needle: &[u8]| {
            hay.windows(needle.len()).any(|w| w == needle)
        };
        // `/roll`: Mode.Formattable (1), 3 substitutions, the middle one a
        // nested `FromKey("LegacyMultiplayer.9")` (mode 2, 19 bytes, 0 subs).
        send(&mut host, "Roll");
        let body = recv_body(&clients[0]);
        assert_eq!(body[0], 255, "BroadcastChatMessage author");
        assert_eq!(body[1], 1, "NetworkText Mode.Formattable");
        assert_eq!(body[2], 12);
        assert_eq!(&body[3..15], b"*{0} {1} {2}");
        assert_eq!(body[15], 3, "three substitutions");
        assert!(contains(&body, b"\x00\x07client1"), "literal name sub");
        assert!(
            contains(&body, b"\x02\x13LegacyMultiplayer.9\x00"),
            "nested Lang.mp[9] FromKey (mode 2, 19 bytes, 0 subs)"
        );
        let back = ServerMessage::read_from(&mut net::NetReader::new(&body)).expect("roll");
        assert!(
            back.text.starts_with("*client1 rolls a "),
            "resolved roll: {}",
            back.text
        );
        // `/death`: Mode.LocalizationKey (2) + LegacyMultiplayer.23 + two
        // literal substitutions (name, deaths).
        send(&mut host, "Death");
        let body = recv_body(&clients[0]);
        assert_eq!(body[0], 255);
        assert_eq!(body[1], 2, "NetworkText Mode.LocalizationKey");
        assert_eq!(body[2], 20);
        assert_eq!(&body[3..23], b"LegacyMultiplayer.23");
        assert_eq!(body[23], 2, "two substitutions");
        assert!(contains(&body, b"\x00\x07client1"), "literal name sub");
        let back = ServerMessage::read_from(&mut net::NetReader::new(&body)).expect("death");
        assert_eq!(back.text, "*client1 was slain 0 times.");
        // `/help` (targeted to the requester): Mode.Formattable template
        // "{0}\n…{11}\n" (50 bytes) + 12 `FromKey` substitutions, the first
        // `ChatCommandDescription.Party` (mode 2, 28 bytes).
        send(&mut host, "Help");
        let body = recv_body(&clients[0]);
        assert_eq!(body[0], 255);
        assert_eq!(body[1], 1, "Help compose is FromFormattable");
        assert_eq!(body[2], 50);
        assert_eq!(&body[3..14], b"{0}\n{1}\n{2}");
        assert_eq!(body[53], 12, "one substitution per command row");
        assert_eq!(body[54], 2, "First sub is FromKey");
        assert_eq!(body[55], 28);
        assert_eq!(&body[56..84], b"ChatCommandDescription.Party");
        let back = ServerMessage::read_from(&mut net::NetReader::new(&body)).expect("help");
        assert!(
            back.text.ends_with('\n'),
            "the C# template ends every row with '\\n'"
        );
    }

    /// AUDIT 4 / p01330 c3587-c3589 — the client LEASHED arm validates the
    /// slot like `LeashedEntity.HandleFullSync`/`HandlePartialSync`
    /// (`LeashedEntity.cs:84-111`): a full sync with a mismatching kind or
    /// anchor is dropped (slot untouched), a partial sync only updates an
    /// existing slot of the same kind and never creates one.
    #[test]
    fn leashed_sync_validates_existing_slot_kind_and_anchor() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = host_app();
        let full = |slot, kind, anchor_x, anchor_y, payload: Vec<u8>| {
            LeashedMessage::FullSync {
                slot,
                kind,
                anchor_x,
                anchor_y,
                payload,
            }
            .encode()
        };
        let partial = |slot, kind, payload: Vec<u8>| {
            LeashedMessage::PartialSync { slot, kind, payload }.encode()
        };
        app.client_module(module_id::LEASHED_ENTITY, &full(4, 2, 10, -4, vec![1, 2]));
        let e = app.net_stores.leashed.get(&4).expect("full sync created the slot");
        assert_eq!(
            (e.kind, e.anchor_x, e.anchor_y, e.payload.clone()),
            (2, 10, -4, vec![1, 2])
        );
        // Mismatching kind or anchor: rejected, the stored slot is untouched.
        app.client_module(module_id::LEASHED_ENTITY, &full(4, 3, 10, -4, vec![9]));
        app.client_module(module_id::LEASHED_ENTITY, &full(4, 2, 11, -4, vec![9]));
        assert_eq!(
            app.net_stores.leashed.get(&4).expect("kept").payload,
            vec![1, 2]
        );
        // A partial sync for an unknown slot creates nothing.
        app.client_module(module_id::LEASHED_ENTITY, &partial(7, 2, vec![5]));
        assert!(!app.net_stores.leashed.contains_key(&7));
        // A partial sync with the wrong kind leaves the payload untouched.
        app.client_module(module_id::LEASHED_ENTITY, &partial(4, 3, vec![8]));
        assert_eq!(
            app.net_stores.leashed.get(&4).expect("kept").payload,
            vec![1, 2]
        );
        // A matching partial sync updates the payload and keeps the anchor.
        app.client_module(module_id::LEASHED_ENTITY, &partial(4, 2, vec![8]));
        let e = app.net_stores.leashed.get(&4).expect("kept");
        assert_eq!(
            (e.kind, e.anchor_x, e.anchor_y, e.payload.clone()),
            (2, 10, -4, vec![8])
        );
    }

    /// AUDIT 4 / p01330 c3578-c3580 — the client PARTICLES arm decodes the
    /// body and runs `ParticleOrchestrator.SpawnParticlesDirect`
    /// (`NetParticlesModule.cs:17-31`) instead of dropping it: kind 28
    /// (`ShimmerBlock`, `ParticleOrchestrator.cs:2358-2377`) consumes its
    /// draws on the bare `Main.rand` stand-in (`rngs.global()`).
    #[test]
    fn client_particles_arm_dispatches_the_orchestra() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = host_app();
        let mut pre = app.rngs.global().clone();
        let body = Particles {
            kind: 28,
            x: 100.0,
            y: 200.0,
            vx: 1.0,
            vy: -1.0,
            info: 0,
            invoker: 0,
        }
        .encode();
        app.client_module(module_id::PARTICLES, &body);
        let post = app.rngs.global().clone().next();
        assert_ne!(
            pre.next(),
            post,
            "the PARTICLES arm dispatched the orchestra (stream advanced) instead of dropping the body"
        );
    }

    /// A08-0011 — the host's module-6 arm (`NetCreativePowersModule.Deserialize`
    /// on the server, `NetCreativePowersModule.cs:16-25`): a shared toggle/slider
    /// applies on the host and is broadcast to every client
    /// (`CreativePowers.cs:481-494, 568-582`); the permission gate refuses
    /// before acting (`CreativePowersHelper.cs:182-197`); a shared button runs
    /// `SkipToTime` (`CreativePowers.cs:407-413, 776-781`); per-player
    /// toggle/slider frames use the sender's slot id (`:66`, `:242`).
    #[test]
    fn a08_0011_host_creative_powers_module_applies_and_broadcasts() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let (server, clients, ids) = server_with_clients(2);
        let (from, other) = (ids[0], ids[1]);
        let mut host = host_app();
        host.remote_players.insert(
            from,
            net::PlayerNet { id: from, ..Default::default() },
        );
        let drain_power = |client: &net::Client| -> Vec<Vec<u8>> {
            let mut out = Vec::new();
            let deadline = std::time::Instant::now() + std::time::Duration::from_millis(120);
            loop {
                let left = deadline.saturating_duration_since(std::time::Instant::now());
                if left.is_zero() {
                    return out;
                }
                match client.events.recv_timeout(left) {
                    Ok(net::ClientEvent::Frame(S2c::NetModule { module, body }))
                        if module == module_id::CREATIVE_POWERS =>
                    {
                        out.push(body);
                    }
                    Ok(_) => {}
                    Err(_) => return out,
                }
            }
        };
        // Shared toggle FreezeTime (wire id 0): [0, 0, 1] -> host sets + broadcasts.
        assert!(!host.creative_powers.toggle(PowerId::FreezeTime));
        host.host_module(&server, from, module_id::CREATIVE_POWERS, &[0, 0, 1]);
        assert!(host.creative_powers.toggle(PowerId::FreezeTime), "host applies the shared toggle");
        assert_eq!(drain_power(&clients[0]), vec![vec![0, 0, 1]], "sender receives the broadcast");
        assert_eq!(drain_power(&clients[1]), vec![vec![0, 0, 1]], "every client receives it");

        // Unknown wire id: ignored, nothing broadcast.
        host.host_module(&server, from, module_id::CREATIVE_POWERS, &[99, 0, 1]);
        assert!(drain_power(&clients[0]).is_empty());

        // Permission gate: locked -> refused, state unchanged, no broadcast.
        host.creative_powers.set_permission_level(
            PowerId::FreezeTime,
            crate::creative::PowerPermissionLevel::LockedForEveryone,
        );
        host.host_module(&server, from, module_id::CREATIVE_POWERS, &[0, 0, 0]);
        assert!(host.creative_powers.toggle(PowerId::FreezeTime), "refused change leaves the state");
        assert!(drain_power(&clients[0]).is_empty(), "refused change is not broadcast");
        // Host-alone: refused for an ordinary client, allowed for a counts-as-host slot.
        host.creative_powers.set_permission_level(
            PowerId::FreezeWind,
            crate::creative::PowerPermissionLevel::CanBeChangedByHostAlone,
        );
        host.host_module(&server, from, module_id::CREATIVE_POWERS, &[10, 0, 1]);
        assert!(!host.creative_powers.freeze_wind());
        assert!(drain_power(&clients[0]).is_empty());
        host.remote_players.get_mut(&from).unwrap().counts_as_host = true;
        host.host_module(&server, from, module_id::CREATIVE_POWERS, &[10, 0, 1]);
        assert!(host.creative_powers.freeze_wind(), "counts_as_host may change host-alone powers");
        assert_eq!(drain_power(&clients[0]), vec![vec![10, 0, 1]]);
        assert_eq!(drain_power(&clients[1]), vec![vec![10, 0, 1]]);

        // Shared slider wind (wire id 6), cache 0.25 -> target -0.8 + 1.6*0.25 = -0.4;
        // the host applies the effect and broadcasts the same [u16][f32] frame.
        let mut wind_body = 6u16.to_le_bytes().to_vec();
        wind_body.extend_from_slice(&0.25f32.to_le_bytes());
        host.host_module(&server, from, module_id::CREATIVE_POWERS, &wind_body);
        assert!((host.wind.speed_target + 0.4).abs() < 1e-6, "host wind target applied");
        assert!((host.creative_powers.slider(PowerId::WindStrength) + 0.4).abs() < 1e-6);
        assert_eq!(drain_power(&clients[0]), vec![wind_body.clone()]);
        assert_eq!(drain_power(&clients[1]), vec![wind_body.clone()]);
        // Locked slider: refused, no broadcast.
        host.creative_powers.set_permission_level(
            PowerId::WindStrength,
            crate::creative::PowerPermissionLevel::LockedForEveryone,
        );
        let mut locked_body = 6u16.to_le_bytes().to_vec();
        locked_body.extend_from_slice(&0.75f32.to_le_bytes());
        host.host_module(&server, from, module_id::CREATIVE_POWERS, &locked_body);
        assert!((host.wind.speed_target + 0.4).abs() < 1e-6, "locked slider leaves the wind");
        assert!(drain_power(&clients[0]).is_empty());
        assert!(drain_power(&clients[1]).is_empty());

        // Shared button SetNoon (wire id 2): no payload; the host runs
        // `SkipToTime(27000, day)`.
        host.world.day_time = false;
        host.world.time = 0.0;
        host.creative_powers.set_permission_level(
            PowerId::SetNoon,
            crate::creative::PowerPermissionLevel::LockedForEveryone,
        );
        host.host_module(&server, from, module_id::CREATIVE_POWERS, &[2, 0]);
        assert_eq!(host.world.time, 0.0, "locked button refused");
        host.creative_powers.set_permission_level(
            PowerId::SetNoon,
            crate::creative::PowerPermissionLevel::CanBeChangedByEveryone,
        );
        host.host_module(&server, from, module_id::CREATIVE_POWERS, &[2, 0]);
        assert!(host.world.day_time && host.world.time == 27000.0, "host runs SkipToTime");

        // Per-player toggle Godmode (wire id 5): the sent player byte is
        // overridden with the sender's slot; the host's own folded row is
        // untouched and the broadcast carries the sender's id (`:66`, `:104-115`).
        assert!(!host.creative_powers.god_mode());
        host.host_module(&server, from, module_id::CREATIVE_POWERS, &[5, 0, 1, 0, 1]);
        assert!(!host.creative_powers.god_mode(), "a remote toggle does not touch the host's own row");
        let expected = vec![5u8, 0, 1, from as u8, 1];
        assert_eq!(drain_power(&clients[0]), vec![expected.clone()]);
        assert_eq!(drain_power(&clients[1]), vec![expected]);

        // Per-player slider SpawnRate (wire id 14): stored for the sender's slot
        // (`:236-254`), the spoofed player byte is overridden, nothing broadcast.
        let mut spawn_body = 14u16.to_le_bytes().to_vec();
        spawn_body.push(9); // spoofed slot
        spawn_body.extend_from_slice(&0.0f32.to_le_bytes());
        host.host_module(&server, from, module_id::CREATIVE_POWERS, &spawn_body);
        assert!(host.creative_powers.spawn_rate_disabled_for(from as usize));
        assert!(!host.creative_powers.spawn_rate_disabled_for(other as usize));
        assert!(
            (host.creative_powers.slider(PowerId::SpawnRate) - 0.5).abs() < 1e-6,
            "host's own spawn-rate row untouched"
        );
        assert!(drain_power(&clients[0]).is_empty(), "per-player slider is not broadcast");
    }

    /// A08-0004 — `NetTeleportPylonModule.Deserialize`'s
    /// `PlayerRequestsTeleport` arm (`NetTeleportPylonModule.cs:68-76`) on the
    /// host: `TeleportPylonsSystem.HandleTeleportRequest`
    /// (`TeleportPylonsSystem.cs:100-207`) runs the gate ladder for the
    /// requester (`from`) over the host's world and NPC homes. Success:
    /// `Teleport(newPos, 9, typeOfPylon)` + `velocity = 0`, `CheckSection`, and
    /// a kind-0 `65 TeleportEntity` broadcast to every client (`:197-201`).
    /// Refusal: the keyed `Net.CannotTeleportToPylon*` chat line goes ONLY to
    /// the requester (`ChatHelper.SendChatMessageToClient`, `:203-206`).
    #[test]
    fn a08_0004_pylon_host_module_teleports_requester_and_refuses_to_requester_only() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let (server, clients, ids) = server_with_clients(2);
        let (from, _other) = (ids[0], ids[1]);
        let mut host = host_app();
        // One Victory pylon (style 8): needs no NPC homes and accepts at any
        // biome; standing in its reach satisfies the "another usable pylon"
        // loop with the pylon itself.
        let mut world = tr_core::World::new("pylon".into(), 800, 400);
        let (px, py) = (100i16, 100i16);
        let ti = world.index(px as i32, py as i32);
        world.tiles[ti] = tr_core::tile::Tile {
            kind: 597,
            frame_x: 8 * 54,
            ..Default::default()
        };
        world.tiles[ti].flags |= tr_core::tile::FLAG_ACTIVE;
        world.tile_entities.place_unchecked(
            tr_core::tile_entities::TeKind::TeleportationPylon,
            px,
            py,
        );
        host.world = world;
        host.remote_players.insert(
            from,
            net::PlayerNet {
                id: from,
                x: px as f32 * 16.0 - 8.0,
                y: py as f32 * 16.0 - 42.0,
                ..Default::default()
            },
        );
        let mut body = vec![2u8];
        body.extend_from_slice(&px.to_le_bytes());
        body.extend_from_slice(&py.to_le_bytes());
        body.push(8); // TeleportPylonType.Victory
        host.host_module(&server, from, module_id::TELEPORT_PYLON, &body);

        // `newPos = PositionInTiles.ToWorldCoordinates() - (0, HeightOffsetBoost)`;
        // the peer has no mount, so the boost is 0.
        let (want_x, want_y) = (px as f32 * 16.0 + 8.0, py as f32 * 16.0 + 8.0);
        let peer = host.remote_players.get(&from).expect("peer snapshot");
        assert_eq!((peer.x, peer.y), (want_x, want_y), "requester moved to the pylon");
        assert_eq!((peer.vx, peer.vy), (0.0, 0.0), "Teleport's velocity = 0");
        assert_eq!(
            host.net_unacked_teleports.get(&from).copied(),
            Some(1),
            "the kind-0 broadcast bumps the subject's unacked teleport counter"
        );
        let drain_teleports = |client: &net::Client| -> Vec<net::TeleportEntity> {
            let mut out = Vec::new();
            let deadline = std::time::Instant::now() + std::time::Duration::from_millis(400);
            loop {
                let left = deadline.saturating_duration_since(std::time::Instant::now());
                if left.is_zero() {
                    return out;
                }
                match client.events.recv_timeout(left) {
                    Ok(net::ClientEvent::Frame(S2c::TeleportEntity(t))) => out.push(t),
                    Ok(_) => {}
                    Err(_) => return out,
                }
            }
        };
        for client in &clients {
            let got = drain_teleports(client);
            assert_eq!(got.len(), 1, "every client gets the msg-65 broadcast");
            assert_eq!(got[0].entity, from as i16);
            assert_eq!(got[0].kind, 0);
            assert_eq!(got[0].style, 9);
            assert_eq!(got[0].extra_info, Some(8), "typeOfPylon rides extraInfo");
            assert_eq!((got[0].x, got[0].y), (want_x, want_y));
            assert!(!got[0].get_pos_from_player);
        }

        // Refusal: the requester is far from any pylon -> NotNear. Only the
        // requester gets the keyed chat line; the host chat log and the other
        // client stay clean, and no TeleportEntity is broadcast.
        host.remote_players.get_mut(&from).unwrap().x = 700.0 * 16.0;
        host.remote_players.get_mut(&from).unwrap().y = 300.0 * 16.0;
        let host_chat_before = host.chat.messages.len();
        host.host_module(&server, from, module_id::TELEPORT_PYLON, &body);
        let key = "Net.CannotTeleportToPylonBecausePlayerIsNotNearAPylon";
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(400);
        let mut refusal = None;
        loop {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            if left.is_zero() {
                break;
            }
            match clients[0].events.recv_timeout(left) {
                Ok(net::ClientEvent::Frame(S2c::NetModule { module, body }))
                    if module == module_id::TEXT =>
                {
                    refusal = ServerMessage::read_from(&mut net::NetReader::new(&body));
                    break;
                }
                Ok(_) => {}
                Err(_) => break,
            }
        }
        let refusal = refusal.expect("the requester got the refusal chat line");
        assert_eq!(refusal.author, 255);
        assert_eq!(refusal.text, crate::lang::text(key));
        assert_eq!(
            refusal.color,
            net::Rgb(255, 240, 20),
            "ChatColors.ServerMessage"
        );
        assert_eq!(
            host.chat.messages.len(),
            host_chat_before,
            "the refusal never lands in the host's own chat log"
        );
        assert!(
            drain_teleports(&clients[1]).is_empty(),
            "no teleport broadcast on refusal"
        );
        // The other client got neither the refusal text nor a teleport.
        let mut other_text = false;
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(120);
        loop {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            if left.is_zero() {
                break;
            }
            match clients[1].events.recv_timeout(left) {
                Ok(net::ClientEvent::Frame(S2c::NetModule { module, .. }))
                    if module == module_id::TEXT =>
                {
                    other_text = true;
                }
                Ok(_) => {}
                Err(_) => break,
            }
        }
        assert!(!other_text, "the other client never sees the refusal");
    }

    fn drain_module_frames(
        client: &net::Client,
        module: u16,
        wait: std::time::Duration,
    ) -> Vec<Vec<u8>> {
        let mut out = Vec::new();
        let deadline = std::time::Instant::now() + wait;
        loop {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            if left.is_zero() {
                return out;
            }
            match client.events.recv_timeout(left) {
                Ok(net::ClientEvent::Frame(S2c::NetModule { module: m, body }))
                    if m == module =>
                {
                    out.push(body);
                }
                Ok(_) => {}
                Err(_) => return out,
            }
        }
    }

    /// A09-0148 — `NetTextModule.DeserializeAsClient` (`NetTextModule.cs:33-40`)
    /// resolves the `NetworkText` through `ChatHelper.DisplayMessage` →
    /// `NetworkText.ToString()` with `Main.HidePassword` (`NetworkText.cs:146-165`):
    /// a `Crossplay.UPNPMessage` body masks its literal substitutions when the
    /// client's `hide_password` setting is on (and only then).
    #[test]
    fn a09_0148_net_text_module_honours_hide_password() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let color = net::Rgb(255, 240, 20);
        let body = net::NetWriter::open(0)
            .u8(255)
            .u8(2) // Mode.LocalizationKey
            .str("Crossplay.UPNPMessage")
            .u8(1)
            .u8(0) // literal substitution
            .str("secret12")
            .rgb(color)
            .finish()[3..]
            .to_vec();
        let masked = net::NetText::from_key(
            "Crossplay.UPNPMessage",
            vec![crate::chat::WireText::literal("secret12")],
        )
        .resolve_with(true);
        let plain = net::NetText::from_key(
            "Crossplay.UPNPMessage",
            vec![crate::chat::WireText::literal("secret12")],
        )
        .resolve_with(false);
        let mut app = host_app();
        app.settings.hide_password = true;
        app.client_module(module_id::TEXT, &body);
        assert_eq!(
            app.chat.messages[0].text, masked,
            "the client TEXT arm resolves with resolve_with(hide_password)"
        );
        assert!(!app.chat.messages[0].text.contains("secret12"));
        let mut app = host_app();
        app.settings.hide_password = false;
        app.client_module(module_id::TEXT, &body);
        assert_eq!(app.chat.messages[0].text, plain);
        // `read_from` keeps the unmasked default; `read_from_with(true)` masks.
        let back = ServerMessage::read_from_with(&mut net::NetReader::new(&body), true)
            .expect("upnp body");
        assert_eq!(back.text, masked);
        assert_eq!(
            ServerMessage::read_from(&mut net::NetReader::new(&body))
                .expect("upnp body")
                .text,
            plain
        );
    }

    /// A09-0149 — `BossDamageCommand.ProcessIncomingMessage`
    /// (`BossDamageCommand.cs:11-25`) on the host: every finished tracker's
    /// `GetReport(Main.player[i])` goes to each ACTIVE player slot `i`
    /// (`SendChatMessageToClient`, targeted, own-name row highlighted), not an
    /// empty scratch monitor. Host player (slot 0) + two peers: each gets its
    /// own report form.
    #[test]
    fn a09_0149_host_bossdamage_relay_sends_per_recipient_reports() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let (server, clients, ids) = server_with_clients(2);
        let (from, other) = (ids[0], ids[1]);
        let mut host = host_app();
        let world = tr_core::World::new("boss".into(), 64, 800);
        host.player = Some(crate::player::Player::spawn(&world));
        host.player_name = "Host".into();
        host.remote_players.insert(
            from,
            net::PlayerNet {
                id: from,
                name: "client1".into(),
                ..Default::default()
            },
        );
        host.remote_players.insert(
            other,
            net::PlayerNet {
                id: other,
                name: "client2".into(),
                ..Default::default()
            },
        );
        let mut slime =
            crate::npc::Npc::new(crate::npc::NpcKind::KingSlime, 0.0, 0.0, 1, 0.0);
        slime.boss = true;
        let life = slime.hp;
        let npcs = vec![slime];
        host.npc_damage_trackers
            .add_damage(&npcs, 0, from as i32, 60, life, Some("client1"));
        host.npc_damage_trackers
            .add_damage(&npcs, 0, host.local_id as i32, 40, life, Some("Host"));
        host.npc_damage_trackers.update(&[], 0, false, false);
        assert_eq!(
            host.npc_damage_trackers.recent_reports("client1").len(),
            1,
            "one finished attempt in RecentAttempts()"
        );
        let before_host_log = host.chat.messages.len();
        host.host_module(
            &server,
            from,
            module_id::TEXT,
            &ChatMessage {
                command: "BossDamage".into(),
                text: String::new(),
            }
            .encode(),
        );
        // Requester (slot 1, client1): report with its own row highlighted.
        let to_from = drain_text_frames(&clients[0], std::time::Duration::from_millis(500));
        assert_eq!(to_from.len(), 1, "client1 gets one report");
        assert!(to_from[0].text.contains("client1"), "{}", to_from[0].text);
        assert!(to_from[0].text.contains("Host"), "{}", to_from[0].text);
        assert!(
            to_from[0].text.contains("[c/FFAF00:"),
            "client1's own row is wrapped: {}",
            to_from[0].text
        );
        assert_eq!(to_from[0].author, 255);
        assert_eq!(to_from[0].color, net::Rgb(50, 255, 130), "ChatColors.World");
        // The other client (slot 2, client2): its own report form, no highlight.
        let to_other = drain_text_frames(&clients[1], std::time::Duration::from_millis(500));
        assert_eq!(to_other.len(), 1, "client2 gets one report");
        assert!(
            !to_other[0].text.contains("[c/FFAF00:"),
            "no own-name row for client2: {}",
            to_other[0].text
        );
        assert!(to_other[0].text.contains("client1"), "{}", to_other[0].text);
        assert!(to_other[0].text.contains("Host"), "{}", to_other[0].text);
        // Host local player (slot 0) shows its own-name report locally.
        assert_eq!(
            host.chat.messages.len(),
            before_host_log + 1,
            "the host's own client receives its loopback report"
        );
        let host_line = &host.chat.messages[0];
        assert_eq!(host_line.color, crate::chat::COLOR_WORLD);
        assert!(host_line.text.contains("Host"), "{}", host_line.text);
        assert!(host_line.text.contains("client1"), "{}", host_line.text);
    }

    /// A09-0173 — `BossDamageCommand.ProcessIncomingMessage`
    /// (`BossDamageCommand.cs:11-25`) sends `NPCDamageTracker.GetReport`
    /// (`NPCDamageTracker.cs:363-410`), a `NetworkText.FromFormattable`: the
    /// wire frame is mode 1 (not a pre-rendered literal) with the keyed Title
    /// (`BossDamageCommand.Title` + `Name.ToNetworkText()`), KillTime and
    /// WorldCreditName substitutions, plus the recipient's own-name row
    /// highlighted in the template.
    #[test]
    fn a09_0173_host_bossdamage_report_wire_is_formattable_and_keyed() {
        use crate::chat::WireText;
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let (server, clients, ids) = server_with_clients(2);
        let (from, other) = (ids[0], ids[1]);
        let mut host = host_app();
        let world = tr_core::World::new("boss".into(), 64, 800);
        host.player = Some(crate::player::Player::spawn(&world));
        host.player_name = "Host".into();
        host.remote_players.insert(
            from,
            net::PlayerNet {
                id: from,
                name: "client1".into(),
                ..Default::default()
            },
        );
        host.remote_players.insert(
            other,
            net::PlayerNet {
                id: other,
                name: "client2".into(),
                ..Default::default()
            },
        );
        let mut slime =
            crate::npc::Npc::new(crate::npc::NpcKind::KingSlime, 0.0, 0.0, 1, 0.0);
        slime.boss = true;
        let life = slime.hp;
        let npcs = vec![slime];
        host.npc_damage_trackers
            .add_damage(&npcs, 0, from as i32, 60, life, Some("client1"));
        // Owner 255 (out of 0..255) is the `WorldCreditEntry`
        // (`NPCDamageTracker.cs:341-348`), a keyed `WorldCreditName` sub.
        host.npc_damage_trackers
            .add_damage(&npcs, 0, 255, 40, life, None);
        host.npc_damage_trackers.update(&[], 0, false, false);
        host.host_module(
            &server,
            from,
            module_id::TEXT,
            &ChatMessage {
                command: "BossDamage".into(),
                text: String::new(),
            }
            .encode(),
        );
        let drain_bodies = |client: &net::Client| -> Vec<Vec<u8>> {
            let mut out = Vec::new();
            let deadline =
                std::time::Instant::now() + std::time::Duration::from_millis(500);
            loop {
                let left = deadline.saturating_duration_since(std::time::Instant::now());
                if left.is_zero() {
                    return out;
                }
                match client.events.recv_timeout(left) {
                    Ok(net::ClientEvent::Frame(S2c::NetModule { module, body }))
                        if module == module_id::TEXT =>
                    {
                        out.push(body)
                    }
                    Ok(_) => {}
                    Err(_) => return out,
                }
            }
        };
        let bodies = drain_bodies(&clients[0]);
        assert_eq!(bodies.len(), 1, "client1 gets one report");
        let mut r = net::NetReader::new(&bodies[0]);
        assert_eq!(r.u8(), Some(255), "author = server");
        assert_eq!(
            r.u8(),
            Some(1),
            "NetworkText mode 1 (Formattable), not a pre-rendered literal"
        );
        let mut r = net::NetReader::new(&bodies[0]);
        let _ = r.u8();
        let decoded = net::NetText::read_from(&mut r).expect("NetworkText body");
        let WireText::Formattable { template, subs } = &decoded.0 else {
            panic!("expected Formattable NetworkText, got {:?}", decoded.0);
        };
        // Sub 0: keyed Title whose substitution is `Name.ToNetworkText()`
        // (keyed, `LocalizedText.cs:136-139`) — `NPCName.KingSlime`.
        match &subs[0] {
            WireText::Key { key, subs } => {
                assert_eq!(key, "BossDamageCommand.Title");
                assert!(
                    matches!(&subs[0], WireText::Key { key, .. }
                        if key.as_str() == "NPCName.KingSlime"),
                    "Name.ToNetworkText() is keyed: {subs:?}"
                );
            }
            other => panic!("title sub is not keyed: {other:?}"),
        }
        // Sub 1: keyed KillTime (the attempt ended without `OnBossKilled`).
        assert!(
            matches!(&subs[1], WireText::Key { key, subs }
                if key.as_str() == "BossDamageCommand.KillTimeEscaped"
                    && subs.len() == 1
                    && matches!(&subs[0], WireText::Literal(t) if t.as_str() == "0:00")),
            "kill time sub: {:?}",
            subs.get(1)
        );
        // Subs 2/3: the literal player credit (60) and the World credit key (40).
        assert_eq!(subs.len(), 4, "title + kill time + two credits");
        assert!(matches!(&subs[2], WireText::Literal(t) if t.as_str() == "client1"));
        assert!(
            matches!(&subs[3], WireText::Key { key, .. }
                if key.as_str() == "BossDamageCommand.WorldCreditName"),
            "world credit is keyed: {:?}",
            subs.get(3)
        );
        // client1's own row `{2}` is wrapped, the world row `{3}` is not.
        assert!(
            template.contains("[c/FFAF00:") && template.contains("{2}]"),
            "own row highlight: {template}"
        );
        let row3 = template
            .lines()
            .find(|l| l.contains("{3}"))
            .expect("world row");
        assert!(!row3.contains("[c/FFAF00:"), "world row not highlighted: {row3}");
        assert_eq!(r.rgb(), Some(net::Rgb(50, 255, 130)), "ChatColors.World");
        let resolved = decoded.resolve();
        assert!(resolved.contains("client1"), "{resolved}");
        assert!(resolved.contains("40"), "{resolved}");
        // client2 gets its own Formattable body with no highlighted row.
        let other_bodies = drain_bodies(&clients[1]);
        assert_eq!(other_bodies.len(), 1, "client2 gets one report");
        let mut r2 = net::NetReader::new(&other_bodies[0]);
        let _ = r2.u8();
        let decoded2 = net::NetText::read_from(&mut r2).expect("NetworkText body");
        let WireText::Formattable { template: t2, .. } = &decoded2.0 else {
            panic!("expected Formattable for client2, got {:?}", decoded2.0);
        };
        assert!(!t2.contains("[c/FFAF00:"), "client2 has no own row: {t2}");
        // The host loopback line is the locally resolved report.
        let host_line = &host.chat.messages[0];
        assert_eq!(host_line.color, crate::chat::COLOR_WORLD);
        assert!(host_line.text.contains("client1"), "{}", host_line.text);
        assert!(host_line.text.contains("40"), "{}", host_line.text);
    }

    /// A09-0150 — `NetParticlesModule.Deserialize` (`NetParticlesModule.cs:22-28`)
    /// on the host: the frame is relayed to every other client AND the host's
    /// own client (Host&Play loopback) runs `SpawnParticlesDirect` — the
    /// orchestra consumes its draws on the host `Main.rand` stream.
    #[test]
    fn a09_0150_host_particles_arm_spawns_locally_and_relays() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let (server, clients, ids) = server_with_clients(2);
        let from = ids[0];
        let mut host = host_app();
        let world = tr_core::World::new("parts".into(), 64, 800);
        host.player = Some(crate::player::Player::spawn(&world));
        let body = Particles {
            kind: 28, // ShimmerBlock (`Spawn_ShimmerBlock` draws on Main.rand)
            x: 100.0,
            y: 200.0,
            vx: 1.0,
            vy: -1.0,
            info: 0,
            invoker: from as u8,
        }
        .encode();
        let mut pre = host.rngs.global().clone();
        host.host_module(&server, from, module_id::PARTICLES, &body);
        assert_ne!(
            pre.next(),
            host.rngs.global().clone().next(),
            "the host ran SpawnParticlesDirect locally"
        );
        let relayed =
            drain_module_frames(&clients[1], module_id::PARTICLES, std::time::Duration::from_millis(400));
        assert_eq!(relayed, vec![body.clone()], "relayed to the other client");
        assert!(
            drain_module_frames(&clients[0], module_id::PARTICLES, std::time::Duration::from_millis(120))
                .is_empty(),
            "not echoed to the sender"
        );
    }

    /// A09-0151 — creative modules 5/7 (`NetCreativeUnlocksModule.cs:17-28`,
    /// `NetCreativeUnlocksPlayerReportModule.cs:17-34`):
    /// - client module-5 applies `[short net id][ushort count]` through
    ///   `SetSacrificeCountDirectly` (clamped 0..=9999, unknown id ignored);
    /// - client module-7 registers a same-team (team > 0) teammate sacrifice;
    /// - host module-7 rewrites the user byte to the sender's slot, relays to
    ///   every other client and applies the team-gated loopback on the host.
    #[test]
    fn a09_0151_creative_unlocks_and_player_report_modules() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        // --- module 5: NetCreativeUnlocksModule on a client.
        let mut app = host_app();
        let mut body = Vec::new();
        body.extend_from_slice(&8i16.to_le_bytes()); // Torch = net id 8
        body.extend_from_slice(&42u16.to_le_bytes());
        app.client_module(module_id::CREATIVE_UNLOCKS, &body);
        assert_eq!(app.research.sacrificed(8), 42);
        body[2..4].copy_from_slice(&50_000u16.to_le_bytes());
        app.client_module(module_id::CREATIVE_UNLOCKS, &body);
        assert_eq!(app.research.sacrificed(8), 9999, "clamped to 9999");
        body[0..2].copy_from_slice(&(-1i16).to_le_bytes());
        app.client_module(module_id::CREATIVE_UNLOCKS, &body);
        assert_eq!(app.research.sacrificed(8), 9999, "unknown net id ignored");
        assert_eq!(
            app.research.sacrificed(9),
            0,
            "the ignored frame did not alias another item"
        );

        let world = tr_core::World::new("creative".into(), 64, 800);
        let report = |user: u8, item: u16, amount: u16| {
            let mut b = vec![user];
            b.extend_from_slice(&item.to_le_bytes());
            b.extend_from_slice(&amount.to_le_bytes());
            b
        };
        // --- module 7: NetCreativeUnlocksPlayerReportModule on a client.
        let mut client = host_app();
        let mut plr = crate::player::Player::spawn(&world);
        plr.team = 1;
        client.player = Some(plr);
        client.remote_players.insert(
            2,
            net::PlayerNet {
                id: 2,
                name: "Mate".into(),
                team: 1,
                ..Default::default()
            },
        );
        client.remote_players.insert(
            3,
            net::PlayerNet {
                id: 3,
                name: "Foe".into(),
                team: 2,
                ..Default::default()
            },
        );
        client.client_module(
            module_id::CREATIVE_UNLOCKS_REPORT,
            &report(2, 8, 30),
        );
        assert_eq!(client.research.sacrificed(8), 30, "same-team report registers");
        client.client_module(
            module_id::CREATIVE_UNLOCKS_REPORT,
            &report(3, 8, 30),
        );
        assert_eq!(
            client.research.sacrificed(8),
            30,
            "another team's report is ignored"
        );
        client.client_module(
            module_id::CREATIVE_UNLOCKS_REPORT,
            &report(99, 8, 30),
        );
        assert_eq!(
            client.research.sacrificed(8),
            30,
            "unknown player slot (team 0) is ignored"
        );
        // Team 0 local player never registers teammate reports.
        client.player.as_mut().unwrap().team = 0;
        client.remote_players.get_mut(&2).unwrap().team = 0;
        client.client_module(
            module_id::CREATIVE_UNLOCKS_REPORT,
            &report(2, 8, 30),
        );
        assert_eq!(
            client.research.sacrificed(8),
            30,
            "team 0 local player is not eligible"
        );

        // --- module 7 on the host: relay + team-gated host loopback.
        let (server, clients, ids) = server_with_clients(2);
        let (from, other) = (ids[0], ids[1]);
        let mut host = host_app();
        let mut hplr = crate::player::Player::spawn(&world);
        hplr.team = 1;
        host.player = Some(hplr);
        host.remote_players.insert(
            from,
            net::PlayerNet {
                id: from,
                name: "client1".into(),
                team: 1,
                ..Default::default()
            },
        );
        host.remote_players.insert(
            other,
            net::PlayerNet {
                id: other,
                name: "client2".into(),
                team: 2,
                ..Default::default()
            },
        );
        // Spoofed user byte 99 is overridden with the sender's slot.
        host.host_module(
            &server,
            from,
            module_id::CREATIVE_UNLOCKS_REPORT,
            &report(99, 8, 25),
        );
        let relayed = drain_module_frames(
            &clients[1],
            module_id::CREATIVE_UNLOCKS_REPORT,
            std::time::Duration::from_millis(400),
        );
        assert_eq!(
            relayed,
            vec![report(from as u8, 8, 25)],
            "relayed to the other client with the sender's slot"
        );
        assert!(
            drain_module_frames(
                &clients[0],
                module_id::CREATIVE_UNLOCKS_REPORT,
                std::time::Duration::from_millis(120)
            )
            .is_empty(),
            "not echoed to the sender"
        );
        assert_eq!(
            host.research.sacrificed(8),
            25,
            "host loopback registers a same-team sender's report"
        );
        // A sender on another team is relayed but not applied on the host.
        host.remote_players.get_mut(&from).unwrap().team = 2;
        host.host_module(
            &server,
            from,
            module_id::CREATIVE_UNLOCKS_REPORT,
            &report(from as u8, 8, 25),
        );
        let _ = drain_module_frames(
            &clients[1],
            module_id::CREATIVE_UNLOCKS_REPORT,
            std::time::Duration::from_millis(200),
        );
        assert_eq!(
            host.research.sacrificed(8),
            25,
            "another team's sender is not applied on the host"
        );
        // Module 5 is client-bound: the server returns false (no relay).
        host.host_module(
            &server,
            from,
            module_id::CREATIVE_UNLOCKS,
            &body,
        );
        assert!(drain_module_frames(
            &clients[1],
            module_id::CREATIVE_UNLOCKS,
            std::time::Duration::from_millis(120)
        )
        .is_empty());
    }

    /// A09-0152 — `ParticleOrchestrator.Spawn_ArmletOfRuinRecharge`
    /// (`ParticleOrchestrator.cs:418-423`) resolves
    /// `Main.player[settings.IndexOfPlayerWhoInvokedThis]` on the full synced
    /// slot table: a relayed module-9 frame whose invoker is a remote slot
    /// spawns at the peer instead of dropping on a 1-element local slice.
    #[test]
    fn a09_0152_client_particles_resolves_remote_invoker_slot() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = host_app();
        app.world = tr_core::World::new("particles".into(), 200, 200);
        app.player = Some(crate::player::Player::spawn(&app.world));
        app.remote_players.insert(
            2,
            net::PlayerNet {
                id: 2,
                x: 100.0,
                y: 120.0,
                ..Default::default()
            },
        );
        // Kind 81 = ArmletOfRuinRecharge, invoker = remote slot 2.
        let body = Particles {
            kind: 81,
            x: 0.0,
            y: 0.0,
            vx: 0.0,
            vy: 0.0,
            info: 0,
            invoker: 2,
        }
        .encode();
        app.client_module(module_id::PARTICLES, &body);
        let active: Vec<_> = app
            .dust
            .slots()
            .iter()
            .filter(|d| d.active)
            .collect();
        assert_eq!(
            active.len(),
            10,
            "the 10 type-15 recharge dusts spawn at the remote invoker"
        );
        assert!(active.iter().all(|d| d.dust_type == 15));
        assert!(
            active
                .iter()
                .all(|d| (d.position.y - (120.0 + 42.0 / 2.0)).abs() < 0.001),
            "dust Y is snapped to the remote player's mid-height (`:428`)"
        );
    }

    /// A09-0154 — `CraftingRequests.HandleRequest` (`CraftingRequests.cs:307-320`)
    /// resolves a recipe-group key through `RecipeGroup.recipeGroups[id -
    /// FakeItemIdOffset]` (`Recipe.cs:21-23`): an out-of-range key throws in C#
    /// (handler aborted, nothing consumed) and must never narrow modulo 65536
    /// onto an unrelated group. `1_065_536` = offset + 65536 would alias group 0
    /// (Birds) and consume the chest's Bird.
    #[test]
    fn a09_0154_crafting_request_rejects_wrapped_recipe_group_key() {
        let mut app = host_app();
        let max = crate::chest::DEFAULT_MAX_ITEMS as usize;
        app.world_chests.clear();
        let mut slots = vec![crate::item::EMPTY_SLOT; max];
        slots[0] = crate::item::ItemSlot {
            kind: 2015, // Bird, a member of recipe group 0
            count: 5,
            ..crate::item::EMPTY_SLOT
        };
        app.world_chests.push(crate::chest::WorldChest {
            tile: (3, 3),
            max_items: max,
            slots,
            ..Default::default()
        });
        let wrapped = CraftingRequest {
            items: vec![(1_065_536, 1)],
            chests: vec![0],
        };
        assert!(
            app.consume_crafting_request(&wrapped).is_none(),
            "a wrapped group key is rejected instead of aliasing group 0"
        );
        assert_eq!(
            app.world_chests[0].slots[0].count, 5,
            "the wrapped request consumed nothing"
        );
        // Just past the 34 registered groups (offset + 34) is also rejected.
        let unknown = CraftingRequest {
            items: vec![(1_000_034, 1)],
            chests: vec![0],
        };
        assert!(app.consume_crafting_request(&unknown).is_none());
        assert_eq!(app.world_chests[0].slots[0].count, 5);
        // A non-group id outside the u16 item space never aliases item 0.
        let negative = CraftingRequest {
            items: vec![(-1, 1)],
            chests: vec![0],
        };
        assert!(app.consume_crafting_request(&negative).is_none());
        // The legitimate group 0 entry (offset + 0) still consumes one Bird.
        let legit = CraftingRequest {
            items: vec![(1_000_000, 1)],
            chests: vec![0],
        };
        assert!(app.consume_crafting_request(&legit).is_some());
        assert_eq!(app.world_chests[0].slots[0].count, 4);
    }

    /// A09-0208 — `NetParticlesModule` producer (`ParticleOrchestrator.cs:52-90`):
    /// a client's `RequestParticleSpawn(clientOnly: false)` sends
    /// `C2s::NetModule{module:9, body: Particles.encode()}` to the server; the
    /// host relays it to the other clients (and runs its local copy); a
    /// Host&Play host (`NetRole::Host`) broadcasts `S2c::NetModule` to every
    /// client; SP (`NetRole::Off`) sends nothing.
    #[test]
    fn a09_0208_net_send_particle_host_broadcasts_and_client_sends() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        // --- client half: app.net = Client(raw_client) sends C2s NetModule (9).
        let (server, mut clients, ids) = server_with_clients(2);
        let raw_client = clients.remove(0);
        let mut client_app = host_app();
        client_app.net = NetRole::Client(raw_client);
        client_app.local_id = ids[0];
        let settings = crate::orchestrator_dust::OrchestraSettings {
            position: glam::Vec2::new(12.5, -4.0),
            movement: glam::Vec2::new(0.25, 3.0),
            info: 7,
            invoker: ids[0] as u8,
        };
        // ParticleOrchestraType.BlackLightningHit (4).
        client_app.net_send_particle(4, &settings);
        let c2s_body = {
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
            loop {
                let left = deadline.saturating_duration_since(std::time::Instant::now());
                assert!(!left.is_zero(), "no C2s NetModule(9) frame arrived");
                match server.events.recv_timeout(left) {
                    Ok(net::ServerEvent::Frame {
                        id,
                        msg: C2s::NetModule { module, body },
                    }) if module == module_id::PARTICLES => {
                        assert_eq!(id, ids[0], "sent from the client's own slot");
                        break body;
                    }
                    Ok(_) => {}
                    Err(_) => panic!("no C2s NetModule(9) frame arrived"),
                }
            }
        };
        let expected = Particles {
            kind: 4,
            x: 12.5,
            y: -4.0,
            vx: 0.25,
            vy: 3.0,
            info: 7,
            invoker: ids[0] as u8,
        };
        assert_eq!(
            c2s_body,
            expected.encode(),
            "NetParticlesModule.Serialize wire body"
        );
        assert_eq!(
            Particles::read_from(&mut net::NetReader::new(&c2s_body)),
            Some(expected),
            "the body round-trips through the host decoder"
        );
        // Host relay: the received C2S body is rebroadcast to the other client.
        let mut host = host_app();
        host.world = tr_core::World::new("parts".into(), 64, 800);
        host.player = Some(crate::player::Player::spawn(&host.world));
        host.host_module(&server, ids[0], module_id::PARTICLES, &c2s_body);
        let relayed = drain_module_frames(
            &clients[0],
            module_id::PARTICLES,
            std::time::Duration::from_millis(400),
        );
        assert_eq!(relayed, vec![c2s_body], "the relay forwarded the module body");
        // --- host half: NetRole::Host broadcasts S2c NetModule (9) to every client.
        let settings_host = crate::orchestrator_dust::OrchestraSettings {
            position: glam::Vec2::new(100.0, 200.0),
            movement: glam::Vec2::ZERO,
            info: 1,
            invoker: 0,
        };
        let loadout_kind = crate::orch_dispatch::d54_kind::LOADOUT_CHANGE;
        host.net = NetRole::Host(server);
        host.net_send_particle(loadout_kind, &settings_host);
        let expected_host = Particles {
            kind: loadout_kind,
            x: 100.0,
            y: 200.0,
            vx: 0.0,
            vy: 0.0,
            info: 1,
            invoker: 0,
        }
        .encode();
        for client in &clients {
            let got = drain_module_frames(
                client,
                module_id::PARTICLES,
                std::time::Duration::from_millis(500),
            );
            assert_eq!(
                got,
                vec![expected_host.clone()],
                "the host broadcast reached every client"
            );
        }
        // --- SP: NetRole::Off sends nothing (no peer, no panic).
        let sp_app = host_app();
        sp_app.net_send_particle(4, &settings);
    }

    /// C0222 (AUDIT-5) — `Main.SkipToTime` (`Main.cs:67036-67039`) sends the
    /// `7 WorldInfo` header on `netMode == 2`. While `host_module` runs, the
    /// poll loop has swapped `self.net` to `NetRole::Off`, so the creative-time
    /// arms must broadcast the fresh header through the passed server.
    #[test]
    fn a5_c0222_creative_time_button_broadcasts_world_info() {
        use crate::creative::{wire_id, PowerId, PowerPermissionLevel};
        let (server, mut clients, ids) = server_with_clients(1);
        let mut host = host_app();
        host.world = tr_core::World::new("clock".into(), 64, 800);
        host.world.day_time = true;
        host.world.time = 1234.0;
        host.creative_powers
            .set_permission_level(PowerId::SetNoon, PowerPermissionLevel::CanBeChangedByEveryone);
        // `NetCreativePowersModule.Deserialize` body: the u16 wire id; the
        // shared button power (`ASharedButtonPower`) has no further payload.
        let body = wire_id(PowerId::SetNoon).to_le_bytes().to_vec();
        host.host_module(&server, ids[0], module_id::CREATIVE_POWERS, &body);
        assert_eq!(host.world.time, 27000.0, "host time changed locally");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        let mut got = None;
        while got.is_none() && std::time::Instant::now() < deadline {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            match clients[0].events.recv_timeout(left) {
                Ok(net::ClientEvent::Frame(S2c::WorldInfo(info))) => got = Some(*info),
                Ok(_) => {}
                Err(_) => break,
            }
        }
        let info = got.expect("creative SetNoon broadcasts S2c::WorldInfo(7)");
        assert_eq!(info.time, 27000, "wire header carries the skipped-to time");
        assert!(info.day_time, "wire header carries the day flag");
    }
}
