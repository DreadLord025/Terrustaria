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
//! The ported set for M6-NET-4: Text (chat), Ping (the RTT diagnostic),
//! Ambience (sky-entity spawn relay) and Particles (the spawn relay, no
//! particle system in the port yet). The remaining ids ride reserved with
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
/// simulate liquids locally, M6-NET-5), 4 NetBestiary (needs the
/// npc-netId → credit-id table), 5/7 NetCreativeUnlocks (+Report) and
///! 6/10 NetCreativePowers (+Permissions) — the creative registry's
/// per-player split is the M6-CREATIVE follow-up — and 8 NetTeleportPylon
/// (the pylon system is not ported yet).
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

/// `SkyEntityType`'s wire byte — the port's declaration order until the C#'s
/// `Terraria/GameContent/Ambience/SkyEntityType.cs` values are pinned.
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
fn sky_kind_to_type(k: crate::ambience::SkyKind) -> SkyEntityType {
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
        Hellbats => SkyEntityType::Hellbats,
        Eyeball => SkyEntityType::Eyeball,
        Meteor => SkyEntityType::Meteor,
        EaterOfSouls => SkyEntityType::EaterOfSouls,
        Crimera => SkyEntityType::Crimera,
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
/// command id ("" for plain chat) and the text.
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
/// author's slot (255 = the server), the literal-mode text and the RGB.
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
        let mode = r.u8()?;
        let text = r.str()?;
        let color = r.rgb()?;
        if mode != 0 {
            // Keyed/format modes carry a substitution list the port does not
            // resolve; keep the raw text (documented in ANALYSIS).
            log::debug!("netmodule text: unsupported mode {mode}");
        }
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
/// three unlock kinds (`BestiaryUnlockType`, `:9-14`); the port sends only
/// `Kill` — the sights/chats trackers are not net-synced yet (their own
/// `NetBestiaryModule.SerializeSight/Chat` halves, `:25-39`, ride the M6
/// follow-up `NPCWasNearPlayerTracker`/`NPCWasChatWithTracker`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BestiaryKill {
    /// `BestiaryUnlockType.Kill` (`NetBestiaryModule.cs:11`) — the body's
    /// leading tag byte.
    pub kind: u8,
    /// The NPC's net id (`(short)npcNetId`, `:20`).
    pub npc_net_id: i16,
    /// `Write7BitEncodedInt(killcount)` (`:21`).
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
    /// The `BestiaryUnlockType.Kill` arm of `Deserialize` (`:49-56`); a
    /// sight/chat body returns `None` (the port does not carry those
    /// trackers).
    pub fn read_from(r: &mut net::NetReader) -> Option<Self> {
        let kind = r.u8()?;
        if kind != 0 {
            return None;
        }
        Some(Self {
            kind,
            npc_net_id: r.i16()?,
            kill_count: r.u7()?,
        })
    }
}

// ---------------------------------------------------------------------------
// Banners (module 11) — `BannerSystem.NetBannersModule` (`BannerSystem.cs:13-122`)
// ---------------------------------------------------------------------------

/// The five `MessageType` arms (`BannerSystem.cs:15-22`). The port does not
/// carry the banner kill/claim store yet; the wire bodies are decoded so a
/// peer's module is consumed instead of dropping the module stream (L7-10).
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
    /// Text runs the chat command on the host and relays the result, Ping and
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
                // The C# routes client commands through the server's command
                // processor (`ChatHelper.cs:72-79`); the port runs its own
                // `ChatMonitor::send` with the sender's name and relays the
                // lines it produced.
                let before = self.chat.messages.len();
                let name = server.slot_name(from);
                // The relayed commands draw the bare-`Main.rand` stand-in
                // (outside every swap — `app/rng.rs`'s `global`).
                self.chat
                    .send(&msg.text, &name, self.rngs.global(), &mut self.emotes);
                let new_lines: Vec<(String, [u8; 3])> = self
                    .chat
                    .messages
                    .iter()
                    .take(self.chat.messages.len().saturating_sub(before).max(0))
                    .map(|l| (l.text.clone(), l.color))
                    .collect();
                // `ChatHelper.BroadcastChatMessageAs` broadcasts to everyone
                // (no ignoreClient): the sender sees its own line through the
                // relay like every other peer.
                for (text, color) in new_lines {
                    let sm = ServerMessage {
                        author: from as u8,
                        text,
                        color: net::Rgb(color[0], color[1], color[2]),
                    };
                    server.broadcast(&S2c::NetModule {
                        module: module_id::TEXT,
                        body: sm.encode(),
                    });
                }
            }
            module_id::PING => {
                // `NetPingModule.Deserialize` (`NetPingModule.cs:16-33`): the
                // host re-broadcasts the marker to everyone but the sender.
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
            // The C# server handles only the banner ClaimRequest
            // (`BannerSystem.cs:109-111`) and the crafting request
            // (`CraftingRequests.cs:76-79`); leashed/scan arms return false
            // (`LeashedEntity.cs:25-28`, `UnbreakableWallScan.cs:13-16`).
            // The port's gameplay stores for these systems are not landed;
            // the bodies are parsed (so the stream is validated) and dropped.
            module_id::BANNERS => {
                let _ = BannerMessage::read_from(&mut r);
            }
            module_id::CRAFTING_REQUESTS => {
                let _ = CraftingRequest::read_from(&mut r);
            }
            module_id::LEASHED_ENTITY => {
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
                self.chat
                    .new_text(sm.text, [sm.color.0, sm.color.1, sm.color.2]);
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
                // The ctx borrows `self.world` immutably while `spawn` needs
                // `&mut self.ambience` — the struct update syntax is not an
                // option across fields, so borrow the pieces.
                let mut amb = std::mem::take(&mut self.ambience);
                amb.spawn(&self.ambience_ctx(), ty, sp.seed);
                self.ambience = amb;
            }
            module_id::PARTICLES => {
                // The port has no particle orchestration yet; the body
                // round-trips and drops here (documented in ANALYSIS).
            }
            module_id::BESTIARY => {
                // `NetBestiaryModule.Deserialize`'s Kill arm
                // (`NetBestiaryModule.cs:49-56`): `SetKillCountDirectly`.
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
                self.bestiary
                    .kills
                    .set_kill_count_directly(entry.credit_id, bk.kill_count as i32);
                // `SetKillCountDirectly`'s first-key hook
                // (`NPCKillsTracker.cs:46-49`) — the client-side reach of
                // `TryGrantingBestiary100PercentAchievement` (`:81-84`).
                let _ = self.achievements.try_grant_bestiary_100(&self.bestiary);
            }
            // The client-side banner/crafting/leashed/scan arms semantically
            // apply to stores the port does not carry yet; the bodies are
            // decoded (validated) and dropped so the module stream stays in
            // sync (L7-10).
            module_id::BANNERS => {
                let _ = BannerMessage::read_from(&mut r);
            }
            module_id::CRAFTING_REQUESTS => {
                let _ = CraftingResponse::read_from(&mut r);
            }
            module_id::LEASHED_ENTITY => {
                let _ = LeashedMessage::read_from(&mut r);
            }
            module_id::UNBREAKABLE_WALL => {
                let _ = UnbreakableWall::read_from(&mut r);
            }
            _ => {}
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
}
