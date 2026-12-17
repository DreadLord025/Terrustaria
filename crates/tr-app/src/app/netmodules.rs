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
use crate::net::{self, C2s, S2c};
use crate::player;

/// The module ids in the C#'s registration order
/// (`Terraria/Initializers/NetworkInitializer.cs:11-25`). The unmapped ones
/// are reserved: 0 NetLiquid (the batched liquid sync — the port's clients
/// simulate liquids locally, M6-NET-5), 5/7 NetCreativeUnlocks (+Report) and
/// 6/10 NetCreativePowers (+Permissions) — the creative registry's
/// per-player split is the M6-CREATIVE follow-up — and 8 NetTeleportPylon
/// (the relay is not ported; `tr_core::pylons` + `render/pylons.rs` cover the
/// single-player system). Module 4 NetBestiary is implemented client-side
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
    pub fn read_from(r: &mut net::NetReader) -> Option<Self> {
        let author = r.u8()?;
        // `NetTextModule.cs:36`: `NetworkText.Deserialize(reader)` — the
        // resolved text (`NetworkText.cs:132-177`), then the RGB (`:37`).
        let text = net::NetText::read_from(r)?.0;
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

/// `NetBestiaryModule`'s body (`NetBestiaryModule.cs:7-73`). The C# carries
/// three unlock kinds (`BestiaryUnlockType`, `:9-14`); the port now decodes
/// all three — `Kill` (`:49-56`), `Chat` (`:57-63`) and `Sight` (`:64-70`) —
/// and `App::client_module` applies them to the `kills`/`chats`/`sights`
/// trackers (`tr_core::bestiary`, a14-m01-4).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BestiaryKill {
    /// `BestiaryUnlockType` (`NetBestiaryModule.cs:9-14`): 0 Kill, 1 Sight,
    /// 2 Chat — the body's leading tag byte.
    pub kind: u8,
    /// The NPC's net id (`(short)npcNetId`, `:20`/`:28`/`:37`).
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
    pub fn write_to(&self, w: net::NetWriter) -> net::NetWriter {
        w.u8(self.kind).i16(self.npc_net_id).u7(self.kill_count)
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
                let mut kill_counts = Vec::with_capacity(n as usize);
                for _ in 0..n {
                    kill_counts.push(r.i32()?);
                }
                let n = r.i16()?.max(0);
                let mut claimable = Vec::with_capacity(n as usize);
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

    /// `DeserializeRequest` (`:51-67`).
    pub fn read_from(r: &mut net::NetReader) -> Option<Self> {
        let n = r.u7()?;
        let mut items = Vec::with_capacity(n as usize);
        for _ in 0..n {
            items.push((r.i32()?, r.u7()?));
        }
        let n = r.u7()?;
        let mut chests = Vec::with_capacity(n as usize);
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

impl App {
    /// Sends a module envelope to the host (the client-side send).
    pub(crate) fn send_module(&self, module: u16, body: &[u8]) {
        if let NetRole::Client(client) = &self.net {
            client.send(&C2s::NetModule {
                module,
                body: body.to_vec(),
            });
        }
    }

    /// Host side: a client's module arrives (`NetManager.Read` on the server).
    /// Text runs the chat command on the host and relays the result, Ping is
    /// added to a listen host's map pool (a dedicated server relays it),
    /// Particles rebroadcast, Ambience is refused like the C#'s
    /// `Deserialize` (`NetAmbienceModule.cs:36-39`), unknown ids are ignored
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
                    // (`SayChatCommand.cs:9-18`) broadcasts the BARE text with
                    // the author byte; each receiver prepends the name tag
                    // (`ChatHelper.cs:86-88`, F2/F3).
                    "" | "Say" => {
                        // `PlayerNet` carries no difficulty, so the sender's
                        // `Player.ChatColor()` is unknowable here; classic
                        // White is the stand-in (the port used to fold this
                        // through the host's own colour). Colour is not what
                        // F2/F3 fix.
                        let color = crate::chat::chat_color(0);
                        // The host shows the prefixed line locally, exactly
                        // like `ChatHelper.DisplayMessage`'s main-player arm.
                        self.chat.new_text_wire(
                            format!("<{name}> {text}"),
                            text.clone(),
                            color,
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
                            let sm = ServerMessage {
                                author: 255,
                                text: crate::lang::text("LegacyMultiplayer.10"),
                                color: net::Rgb(
                                    crate::chat::COLOR_SERVER_MESSAGE[0],
                                    crate::chat::COLOR_SERVER_MESSAGE[1],
                                    crate::chat::COLOR_SERVER_MESSAGE[2],
                                ),
                            };
                            server.send(
                                from,
                                &S2c::NetModule {
                                    module: module_id::TEXT,
                                    body: sm.encode(),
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
                                self.chat.new_text_wire(
                                    format!("<{name}> {}", sm.text),
                                    sm.text.clone(),
                                    color,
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
                    // Every other command: `ProcessIncomingMessage` runs it
                    // on the host with the sender's name
                    // (`ChatCommandProcessor.cs:99-111`); the lines it
                    // produces broadcast as the server (author 255), like the
                    // C#'s own Broadcast calls.
                    other => {
                        // `RPS`/`Emoji` have an empty `ProcessIncomingMessage`
                        // (`RockPaperScissorsCommand.cs:8-10`,
                        // `EmojiCommand.cs:42-44`): the outgoing side already
                        // made/requested the bubble, so a relayed copy is a
                        // no-op on the host.
                        if crate::chat::command_runs_on_outgoing_side(other) {
                            return;
                        }
                        let before = self.chat.messages.len();
                        // The relayed commands draw the bare-`Main.rand`
                        // stand-in (outside every swap — `app/rng.rs`'s
                        // `global`).
                        // `Death`/`PVPDeath`/`AllDeath` read the SENDER's
                        // counters (`DeathCommand.cs:11`, `PVPDeathCommand.cs:11`,
                        // `AllDeathCommand.cs:12-26`), carried on the peer's
                        // `net::PlayerNet` snapshot — not the host's player.
                        let deaths = self
                            .remote_players
                            .get(&from)
                            .map(|p| (p.deaths_pve, p.deaths_pvp));
                        self.chat.execute_command_with_deaths(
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
                        // walk the new head back to front.
                        let new_lines: Vec<(String, [u8; 3], bool)> = self
                            .chat
                            .messages
                            .iter()
                            .take(self.chat.messages.len().saturating_sub(before).max(0))
                            .rev()
                            .map(|l| (l.original.clone(), l.color, l.broadcast))
                            .collect();
                        // `ChatHelper.BroadcastChatMessageAs` fans out; a
                        // targeted command's line (`new_text_local`, F10) goes
                        // only to the caller (`SendChatMessageToClient`).
                        for (text, color, broadcast) in new_lines {
                            let sm = ServerMessage {
                                author: 255,
                                text,
                                color: net::Rgb(color[0], color[1], color[2]),
                            };
                            let msg = S2c::NetModule {
                                module: module_id::TEXT,
                                body: sm.encode(),
                            };
                            if broadcast {
                                server.broadcast(&msg);
                            } else {
                                server.send(from, &msg);
                            }
                        }
                    }
                }
            }
            module_id::PING => {
                // `NetPingModule.Deserialize` (`NetPingModule.cs:16-25`):
                // `Main.dedServ` relays the marker to everyone but the sender;
                // otherwise (`Main.dedServ == false`, a listen host) the
                // marker is added to the host's own map pool and not relayed.
                // The port has no dedicated-server binary, so a host with a
                // local player is the listen case.
                let Some(p) = Ping::read_from(&mut r) else {
                    return;
                };
                if self.player.is_some() {
                    if let Some(m) = self.map.as_mut() {
                        m.add_ping([p.x, p.y]);
                    }
                } else {
                    server.broadcast_except(
                        &S2c::NetModule {
                            module,
                            body: Ping { x: p.x, y: p.y }.encode(),
                        },
                        from,
                    );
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
            }
            module_id::AMBIENCE => {
                // The C# refuses ambience messages on a server
                // (`NetAmbienceModule.cs:36-39`): the host is the only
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
            _ => {}
        }
    }

    /// Client side: a module arrives from the host.
    pub(crate) fn client_module(&mut self, module: u16, body: &[u8]) {
        let mut r = net::NetReader::new(body);
        match module {
            module_id::TEXT => {
                let Some(sm) = ServerMessage::read_from(&mut r) else {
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
                    }
                    let name = self.author_name(sm.author);
                    format!("{} {}", crate::chat::name_tag(&name), sm.text)
                } else {
                    sm.text
                };
                self.chat.new_text(text, color);
            }
            module_id::PING => {
                // `NetPingModule.Deserialize` on a peer
                // (`NetPingModule.cs:27-31`): `Main.Pings.Add(position)` - the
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
                // `NetAmbienceModule.Deserialize` (`:34`): the spawn runs as
                // `Spawn(Main.player[playerId], type, seed)` — the anchor is
                // the packet's player, not whoever receives it.
                let anchor = self.ambience_anchor(sp.player);
                // The ctx borrows `self.world` immutably while `spawn` needs
                // `&mut self.ambience` — the struct update syntax is not an
                // option across fields, so borrow the pieces.
                let mut amb = std::mem::take(&mut self.ambience);
                amb.spawn(&self.ambience_ctx_at(anchor), ty, sp.seed);
                self.ambience = amb;
            }
            module_id::PARTICLES => {
                // The port has no particle orchestration yet; the body
                // round-trips and drops here (documented in ANALYSIS).
            }
            module_id::BESTIARY => {
                // `NetBestiaryModule.Deserialize`'s three arms
                // (`NetBestiaryModule.cs:47-71`): Kill -> `SetKillCountDirectly`,
                // Chat -> `Chats.SetWasChatWithDirectly`, Sight ->
                // `Sights.SetWasSeenDirectly` (a14-m01-4).
                let Some(bk) = BestiaryKill::read_from(&mut r) else {
                    return;
                };
                let Some(kind) = crate::npc::kind_from_net_id(bk.npc_net_id as i32) else {
                    return;
                };
                // A `Hide = true` kind has no roster entry (`bestiary-roster`);
                // the C# tracker would key a credit no `BestiaryEntry` reads.
                let Some(entry) = crate::bestiary::try_entry_for_npc(kind.0, kind.1) else {
                    return;
                };
                match bk.kind {
                    // `:49-56`.
                    0 => {
                        self.bestiary
                            .kills
                            .set_kill_count_directly(entry.credit_id, bk.kill_count as i32);
                        // `SetKillCountDirectly`'s first-key hook
                        // (`NPCKillsTracker.cs:46-49`) — the client-side reach of
                        // `TryGrantingBestiary100PercentAchievement` (`:81-84`).
                        let _ = self.achievements.try_grant_bestiary_100(&self.bestiary);
                    }
                    // `:57-63`.
                    1 => self.bestiary.set_was_seen_directly(entry.credit_id),
                    // `:64-70`.
                    2 => self.bestiary.set_was_chat_with_directly(entry.credit_id),
                    _ => {}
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
                // request, so there is no pending craft to grant/refund; the
                // response is validated and dropped (documented in ANALYSIS).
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
                        let e = self
                            .net_stores
                            .leashed
                            .entry(slot)
                            .or_insert_with(LeashedEntity::default);
                        e.kind = kind;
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
        let requirements: Vec<crate::craft::Requirement> = req
            .items
            .iter()
            .map(|(id, stack)| {
                if *id >= FAKE_ITEM_ID_OFFSET {
                    let group = (*id - FAKE_ITEM_ID_OFFSET) as u16;
                    crate::craft::Requirement {
                        item: 0,
                        stack: *stack,
                        group,
                    }
                } else {
                    crate::craft::Requirement {
                        item: u16::try_from(*id).unwrap_or(0),
                        stack: *stack,
                        group: crate::craft::NO_GROUP,
                    }
                }
            })
            .collect();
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
            player_y: self.player.as_ref().map_or(self.camera.y, |p| p.y),
            day_rate: self.world.day_rate(),
        }
    }

    /// `NetAmbienceModule.Deserialize`'s anchor (`:34`): the centre of the
    /// player the packet names (`VirtualCamera.Center = Player.Center`,
    /// `Graphics/VirtualCamera.cs:13`). A peer snapshot supplies theirs; the
    /// local player (or an id with no snapshot) keeps the local centre, which
    /// is the frame's own reading.
    pub(crate) fn ambience_anchor(&self, player_id: u8) -> (Vec2, f32) {
        let id = player_id as u32;
        if id != self.local_id {
            if let Some(p) = self.remote_players.get(&id) {
                return (
                    Vec2::new(p.x + player::WIDTH * 0.5, p.y + player::HEIGHT * 0.5),
                    p.y,
                );
            }
        }
        self.player.as_ref().map_or((self.camera, self.camera.y), |p| {
            (
                Vec2::new(p.x + player::WIDTH * 0.5, p.y + player::HEIGHT * 0.5),
                p.y,
            )
        })
    }

    /// [`App::ambience_ctx`] with the relayed spawn's anchor swapped in —
    /// `player_center`/`player_y` are the only player-position fields the
    /// scheduler reads.
    pub(crate) fn ambience_ctx_at(&self, anchor: (Vec2, f32)) -> AmbienceCtx<'_> {
        AmbienceCtx {
            player_center: anchor.0,
            player_y: anchor.1,
            ..self.ambience_ctx()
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
    /// `AmbienceServer.cs:199-202`).
    pub(crate) fn take_unsent_ambience(&mut self) -> Vec<(SkyEntityType, i32)> {
        let mut out = Vec::new();
        for e in &mut self.ambience.entities {
            if e.net_sent {
                continue;
            }
            e.net_sent = true;
            out.push((sky_kind_to_type(e.kind), e.net_seed));
        }
        out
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

    /// The host's particle spawn relay (`ParticleOrchestrator
    /// .BroadcastOrRequestParticleSpawn`, `ParticleOrchestrator.cs:79-90`).
    pub(crate) fn broadcast_particles(server: &net::Server, p: Particles) {
        server.broadcast(&S2c::NetModule {
            module: module_id::PARTICLES,
            body: p.encode(),
        });
    }
}

/// A tiny encode helper: the bodies above build a frame-less byte string, so
/// the module writer opens at offset 0 (the envelope is added by the
/// transport) and the body is the frame minus its 3-byte header.
pub(crate) trait ModuleBody {
    fn encode(&self) -> Vec<u8>;
}

impl ModuleBody for ChatMessage {
    fn encode(&self) -> Vec<u8> {
        self.write_to(net::NetWriter::open(0)).finish()[3..].to_vec()
    }
}

impl ModuleBody for ServerMessage {
    fn encode(&self) -> Vec<u8> {
        self.write_to(net::NetWriter::open(0)).finish()[3..].to_vec()
    }
}

impl ModuleBody for Ping {
    fn encode(&self) -> Vec<u8> {
        self.write_to(net::NetWriter::open(0)).finish()[3..].to_vec()
    }
}

impl ModuleBody for AmbienceSpawn {
    fn encode(&self) -> Vec<u8> {
        self.write_to(net::NetWriter::open(0)).finish()[3..].to_vec()
    }
}

impl ModuleBody for Particles {
    fn encode(&self) -> Vec<u8> {
        self.write_to(net::NetWriter::open(0)).finish()[3..].to_vec()
    }
}

impl ModuleBody for BestiaryKill {
    fn encode(&self) -> Vec<u8> {
        self.write_to(net::NetWriter::open(0)).finish()[3..].to_vec()
    }
}

impl ModuleBody for BannerMessage {
    fn encode(&self) -> Vec<u8> {
        self.write_to(net::NetWriter::open(0)).finish()[3..].to_vec()
    }
}

impl ModuleBody for CraftingRequest {
    fn encode(&self) -> Vec<u8> {
        self.write_to(net::NetWriter::open(0)).finish()[3..].to_vec()
    }
}

impl ModuleBody for CraftingResponse {
    fn encode(&self) -> Vec<u8> {
        self.write_to(net::NetWriter::open(0)).finish()[3..].to_vec()
    }
}

impl ModuleBody for LeashedMessage {
    fn encode(&self) -> Vec<u8> {
        self.write_to(net::NetWriter::open(0)).finish()[3..].to_vec()
    }
}

impl ModuleBody for UnbreakableWall {
    fn encode(&self) -> Vec<u8> {
        self.write_to(net::NetWriter::open(0)).finish()[3..].to_vec()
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

    #[test]
    fn banner_bodies_round_trip() {
        for msg in [
            BannerMessage::FullState {
                kill_counts: vec![1, 2, 50],
                claimable: vec![0, 3],
            },
            BannerMessage::KillCount {
                banner: 7,
                count: 42,
            },
            BannerMessage::ClaimCount {
                banner: 7,
                count: 2,
            },
            BannerMessage::ClaimRequest {
                banner: 7,
                amount: 1,
            },
            BannerMessage::ClaimResponse {
                banner: 7,
                amount: 1,
                granted: true,
            },
        ] {
            let body = msg.encode();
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
        assert_eq!(
            CraftingRequest::read_from(&mut net::NetReader::new(&body)),
            Some(req)
        );
        for granted in [false, true] {
            let body = CraftingResponse(granted).encode();
            assert_eq!(
                CraftingResponse::read_from(&mut net::NetReader::new(&body)),
                Some(CraftingResponse(granted))
            );
        }
    }

    #[test]
    fn leashed_bodies_round_trip() {
        for msg in [
            LeashedMessage::Remove { slot: 3 },
            LeashedMessage::FullSync {
                slot: 3,
                kind: 2,
                anchor_x: 10,
                anchor_y: -4,
                payload: vec![1, 2, 3],
            },
            LeashedMessage::PartialSync {
                slot: 3,
                kind: 2,
                payload: vec![9],
            },
        ] {
            let body = msg.encode();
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
        assert_eq!(
            UnbreakableWall::read_from(&mut net::NetReader::new(&body)),
            Some(msg)
        );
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
}
