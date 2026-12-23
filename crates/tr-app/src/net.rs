//! Multiplayer for Terraria-Rust: the packet core plus the join handshake,
//! layered on a threaded TCP transport.
//!
//! The wire format is a port of the C# side: every frame is
//! `[u16 LE length][u8 message id][body]` with the length counting the whole
//! packet (minimum 3, maximum 65535 — `NetMessage.cs:1782-1789`, the
//! `CheckBytes` length check at `NetMessage.cs:2619-2701`, the `NetPacket`
//! header at `Terraria/Net/NetPacket.cs:19-42`). The join sequence — the
//! client states 0→10 (`Netplay.cs:712-797` plus the state changes in the
//! `MessageBuffer.cs` cases) and the server-side slot states with the `GetData`
//! accept gate (`MessageBuffer.cs:140-143`, `:159-172`) — drives the handshake.
//!
//! Transport: a listener thread plus one reader and one writer thread per peer
//! (the C# `AsyncReceive`/`AsyncSend` callbacks, `Netplay.cs:712-797`), so the
//! render loop never blocks on a socket: it only drains typed messages through
//! an mpsc queue (`Netplay.UpdateServerInMainThread`/`UpdateClientInMainThread`,
//! `Netplay.cs:152`, `:441-447` — the C# does the same on its main thread).
//! Decoding and the state machines are *not* in the reader threads: the gate
//! needs the game-thread state, so frames arrive as typed messages and
//! `netglue` runs the transition tables.

use std::collections::{HashMap, VecDeque};
use std::io::{Read, Write};

use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;
use flate2::Compression;
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// `"Terraria" + 329` — the version literal both sides compare
/// (`NetMessage.cs:135` writes it, `MessageBuffer.cs:204` reads it).
///
/// AUDIT a14-g01-2: the reference tree is the decompiled 1.4.6.2, which writes
/// `writer.Write("Terraria" + 329)` (`NetMessage.cs:135`) and compares
/// `reader.ReadString() == "Terraria" + 329` (`MessageBuffer.cs:204`). The
/// port previously carried `"Terraria326"`, a 1.4.5.8-era literal; 1.4.6.2
/// is 329, so that historical value is intentionally retired here to keep the
/// wire 1:1 with the source.
pub const CONNECT_VERSION: &str = "Terraria329";

/// `Main.timeOut`-equivalent: a silent peer is dropped after this idle span.
/// The C# terminates at `TimeOutTimer > 7200` ticks (`Main.cs:66429-66437`
/// server, `:66358-66364` client) ≈ 2 minutes at 60 ticks/s.
pub const IDLE_TIMEOUT: Duration = Duration::from_secs(120);

/// The accelerated deadline for a `FRESH` (State 0) slot: the C# adds 3 extra
/// ticks per update while `State == 0` (`Main.cs:66430-66433`), so the same
/// `> 7200` threshold is reached in 7200/4 = 1800 ticks ≈ 30 s. A socket that
/// never sent `1 Connect` is therefore held 4× shorter than an in-world peer.
const IDLE_TIMEOUT_FRESH: Duration = Duration::from_secs(30);

/// `Netplay.Clients` array size 256 (`Netplay.cs:75`); the `Netplay.MaxConnections = 256`
/// const (`Netplay.cs:65`) is unused. Server-full = `ProcessPendingConnections`
/// (`Netplay.cs:246-263`) → `FindNextOpenClientSlot` (`:852-862`) over
/// `Main.maxNetPlayers` → `KickClient(..., "CLI.ServerIsFull")` (`:261`).
pub const MAX_CONNECTIONS: usize = 256;

/// `Player.nameLen` (`Player.cs:1422`) — the name check in `MessageBuffer.cs:400`.
pub const NAME_LEN: usize = 20;

// ===========================================================================
// Message ids
// ===========================================================================

/// The `MessageID` ids (`MessageBuffer.cs:181-4483`'s switch). M6-NET-1 ports
/// the handshake set; the entity/tile ids (10 TileBlock, 13 PlayerState,
/// 21 ItemDrop, 23 NPCInfo, …) land with M6-NET-2/3.
pub mod id {
    /// `0 NeverCalled` (`MessageID.cs:7`) — the table's sentinel start id; no
    /// writer or reader arm ever uses it (AUDIT 18/a18-196, 199, 200).
    pub const NEVER_CALLED: u8 = 0;
    pub const CONNECT: u8 = 1; // MessageBuffer.cs:182-223 — client→server version string
    pub const DISCONNECT: u8 = 2; // MessageBuffer.cs:224-253 — server→client reason
    pub const PLAYER_ID: u8 = 3; // MessageBuffer.cs:254-308
    pub const PLAYER_INFO: u8 = 4; // MessageBuffer.cs:309-423
    pub const PLAYER_INVENTORY: u8 = 5; // MessageBuffer.cs:424-486
    pub const WORLD_REQUEST: u8 = 6; // MessageBuffer.cs:487-497 — no body
    pub const WORLD_INFO: u8 = 7; // MessageBuffer.cs:498-710 — the world header
    pub const SPAWN_REQUEST: u8 = 8; // MessageBuffer.cs:711-923
    pub const STATUS: u8 = 9; // MessageBuffer.cs:924-935 — load progress
    pub const PLAYER_ACTIVE: u8 = 14; // MessageBuffer.cs:1113-1146
    pub const TILE_BLOCK: u8 = 10; // NetMessage.cs:430-432 / MessageBuffer.cs:936-941
    pub const NET_MODULE: u8 = 82; // NetPacket.cs:19-42 / MessageBuffer.cs:3335-3337
    pub const NPC_STRIKE: u8 = 28; // NetMessage.cs:852-859 / MessageBuffer.cs:1841-1893
    pub const PROJECTILE: u8 = 27; // NetMessage.cs:782-851 / MessageBuffer.cs:1761-1840
    pub const PROJECTILE_DEAD: u8 = 29; // NetMessage.cs:860-863 / MessageBuffer.cs:1900-1925
    pub const SECTION_RANGE: u8 = 20; // NetMessage.cs:549-651 / MessageBuffer.cs:1387-1496
    pub const PLAYER_HP: u8 = 16; // MessageBuffer.cs:1147-1170
    pub const PASSWORD_REQUEST: u8 = 37; // MessageBuffer.cs:2278-2290 — no body
    pub const PASSWORD: u8 = 38; // MessageBuffer.cs:2291-2304
    pub const PLAYER_SPAWN: u8 = 12; // MessageBuffer.cs:948-1003
    /// `49 InitialSpawn` (`MessageID.cs:111`): the *client* spawns into the
    /// world - the last message of the join bundle
    /// (`MessageBuffer.cs:2522-2528`). The port used to call
    /// this `WORLD_COMPLETE` and read it as "world stream done"; the stream is
    /// in fact complete when the section walk ends, and this id only means
    /// `State 6 -> 10` + `Player.Spawn(SpawningIntoWorld)`.
    pub const INITIAL_SPAWN: u8 = 49;
    /// `154 Ping` (`MessageID.cs:322`): the RTT round trip -
    /// `Ping.Update` (`Net/Ping.cs:23-35`) sends it only when
    /// `(Main.showFrameRate || DebugOptions.Shared_ServerPing > 0)`, no probe is
    /// in flight, and 250 ms elapsed (one outstanding ping); the server echoes it
    /// straight back, the client clears the wait via `Ping.PingRecieved()`
    /// (`MessageBuffer.cs:4525-4534`). Note the port used NetModule 2 for this
    /// before; module 2 is `NetPingModule`, the *map* ping relay.
    pub const PING: u8 = 154;
    pub const CHEST_OPEN_REQUEST: u8 = 31; // MessageBuffer.cs:1943-1971
    pub const CHEST_ITEM: u8 = 32; // MessageBuffer.cs:1972-1994 / NetMessage.cs:872-886
    pub const PLAYER_CHEST: u8 = 33; // MessageBuffer.cs:1995-2058 / NetMessage.cs:887-920
    pub const SIGN_REQUEST: u8 = 46; // MessageBuffer.cs:2439-2450
    pub const SIGN_DATA: u8 = 47; // MessageBuffer.cs:2451-2481 / NetMessage.cs:988-995
    pub const PLAYER_BUFFS: u8 = 50; // MessageBuffer.cs:2529-2556 / NetMessage.cs:1005-1018
    /// `51 MiscDataSync` (`MessageID.cs:115`): the (player, kind) pair —
    /// kind 5 is the Torch God bestiary-kill request (`Player.cs:45241`'s
    /// `SendData(51, …, 5f)` → `MessageBuffer.cs:2589-2596` registers the
    /// 664 kill on the server). W4-f33.
    pub const MISC_DATA_SYNC: u8 = 51; // MessageBuffer.cs:2557-2612 / NetMessage.cs:1019-1022
    pub const ADD_NPC_BUFF: u8 = 53; // MessageBuffer.cs:2647-2658 / NetMessage.cs:1028-1032
    pub const NPC_BUFFS: u8 = 54; // MessageBuffer.cs:2659-2675 / NetMessage.cs:1033-1049
    pub const HIT_SWITCH: u8 = 59; // MessageBuffer.cs:2764-2776 / NetMessage.cs:1073-1076
    /// `19 ToggleDoorState` (`MessageID.cs:47` — W4-f11 seam 8.2): the
    /// wiring arms' door/gate/trapdoor echo (`Wiring.cs:1450`/`:1458`/
    /// `:1465`/`:1480`/`:1485` → `NetMessage.cs:537-542`,
    /// `MessageBuffer.cs:1299-1334`). KEEP-ONE-BY-UNION: g48's
    /// `net_apply.rs` lands the same id/struct/codec — byte-identical body,
    /// trivial merge dedupe.
    pub const DOOR_TOGGLE: u8 = 19;
    pub const PLAYER_CHEST_INDEX: u8 = 80; // MessageBuffer.cs:3216-3227 / NetMessage.cs:1175-1178
    pub const CHEST_SIZE: u8 = 155; // MessageBuffer.cs:4429-4438 / NetMessage.cs:1650-1653
    pub const CHEST_NAME: u8 = 69; // MessageBuffer.cs:3059-3078 / NetMessage.cs:1334-1341
    /// `81 CombatTextInt` (S1-I-1 wave I): a peer's damage number —
    /// `(float)x, (float)y, RGB, (int)amount` (`NetMessage.cs:1192-1200`,
    /// `MessageBuffer.cs:3319-3326`, host→client only).
    pub const COMBAT_TEXT_INT: u8 = 81;
    /// `119 CombatTextString` (W4-g50, S1-I-4): a peer's combat text —
    /// `(float)x, (float)y, RGB, NetworkText` (`NetMessage.cs:1188-1196`,
    /// `MessageBuffer.cs:3235-3242`, host→client only; the 81 string twin).
    pub const COMBAT_TEXT_STRING: u8 = 119;
    /// `84 PlayerStealth` (W4-g50, S1-I-4): `(byte)plr + (float)stealth`
    /// (`MessageID.cs:182`, `NetMessage.cs:1197-1204`,
    /// `MessageBuffer.cs:3338-3352` — the host overrides the id to the
    /// sender and relays). Both directions.
    pub const PLAYER_STEALTH: u8 = 84;
    /// `92 SyncExtraValue` (`MessageID.cs:198`) — `(short)` npc slot,
    /// `(int)` value, two `(float)`s (`NetMessage.cs:1321-1326`,
    /// `MessageBuffer.cs:3442-3461`): a DELTA in on the client→host leg,
    /// the accumulated TOTAL out on the host→client leg. Both directions.
    pub const NPC_EXTRA_VALUE: u8 = 92;
    /// `86 TileEntitySharing` (W4-g50, S1-I-4): `(int)` id + `(bool)`
    /// present + the `TileEntity.Write(networkSend: true)` record when
    /// present (`MessageID.cs:186`, `NetMessage.cs:1216-1225`,
    /// `MessageBuffer.cs:3272-3293`, host→client only).
    pub const TILE_ENTITY_SHARING: u8 = 86;

    // ---- W4-g51 FINAL: the 8 BIG apply-owner-needed ids' codecs, lifted
    // from origin/task/W4-f21-net-ids-verify-tail 5274a097 (the TE families
    // + the dryad). The g50 86/87 seams (write_net/read_net/add_net) ride
    // tr-core; the consumers land in netglue (the TE store is the consumer
    // now — the draw halves stay d57-TE-render / M7-TE-2).

    /// `87 TileEntityPlacement` (W4-g50, S1-I-4): `(short)x, (short)y,
    /// (byte)type` (`MessageID.cs:188`, `NetMessage.cs:1227-1231`,
    /// `MessageBuffer.cs:3294-3305`, client→host only).
    pub const TILE_ENTITY_PLACEMENT: u8 = 87;
    /// `88 ItemTweaker` (W4-g50, S1-I-4): `(short)` item slot + two
    /// BitsBytes gating the `Item.inner` stat writes
    /// (`MessageID.cs:190`, `NetMessage.cs:1232-1296`,
    /// `MessageBuffer.cs:3306-3376`, host→client only).
    pub const ITEM_TWEAKER: u8 = 88;
    /// `89 ItemFrameTryPlacing` (W4-g50, S1-I-4): `(short)x, (short)y,
    /// (short)type, (byte)prefix, (short)stack` (`MessageID.cs:192`,
    /// `NetMessage.cs:1297-1306`, `MessageBuffer.cs:3377-3393`,
    /// client→host only).
    pub const ITEM_FRAME_TRY_PLACING: u8 = 89;
    /// `90 SpawnInstancedItem` (W4-g50, S1-I-4): the `21 ItemDrop` body
    /// verbatim (`NetMessage.cs:646-669`'s shared `case 21: case 90:`);
    /// the client marks the drop instanced + reserved for itself
    /// (`MessageBuffer.cs:1489-1493`). Host→client, one target per player
    /// (`WorldItem.MakeInstanced`, `WorldItem.cs:321-336`).
    pub const SPAWN_INSTANCED_ITEM: u8 = 90;
    /// `91 SyncEmoteBubble` (`MessageID.cs:196`) — an emote bubble's
    /// create/update/removal (`NetMessage.cs:1307-1320`,
    /// `MessageBuffer.cs:3394-3441`; the host's `EmoteBubble.NewBubble`/
    /// `NewBubbleNPC` sends, `EmoteBubble.cs:128`, `:147`).
    pub const EMOTE_BUBBLE: u8 = 91;
    /// `95 MurderSomeoneElsesPortal` (W4-g50, S1-I-4): `(ushort)` owner +
    /// `(byte)` form (`MessageID.cs:204`, `NetMessage.cs:1333-1336`,
    /// `MessageBuffer.cs:3519-3537`, client→host only).
    pub const MURDER_PORTAL: u8 = 95;
    /// `96 TeleportPlayerThroughPortal` (W4-g50, S1-I-4): `(byte)` player,
    /// `(short)` color, dest Vector2, live-velocity Vector2
    /// (`MessageID.cs:206`, `NetMessage.cs:1391-1400`,
    /// `MessageBuffer.cs:3538-3557`). Both directions.
    pub const TELEPORT_PLAYER_PORTAL: u8 = 96;
    /// `99 MinionRestTargetUpdate` (W4-g50, S1-I-4): `(byte)` player +
    /// `MinionRestTargetPoint` Vector2 (`MessageID.cs:212`,
    /// `NetMessage.cs:1383-1386`, `MessageBuffer.cs:3570-3583`). Both
    /// directions — the host forces the id and relays.
    pub const MINION_REST_TARGET: u8 = 99;
    /// `115 MinionAttackTargetUpdate` (W4-g50, S1-I-4): `(byte)` player +
    /// `(short)MinionAttackTargetNPC` (`MessageID.cs:244`,
    /// `NetMessage.cs:1387-1390`, `MessageBuffer.cs:3584-3597`). Both
    /// directions — the host forces the id and relays.
    pub const MINION_ATTACK_TARGET: u8 = 115;
    /// `100 TeleportNPCThroughPortal` (W4-g50, S1-I-4): `(ushort)` npc,
    /// `(short)` color, dest Vector2, live-velocity Vector2
    /// (`MessageID.cs:214`, `NetMessage.cs:1361-1369`,
    /// `MessageBuffer.cs:3598-3610`). The port models this as S2c-only; the
    /// C# reader has no `netMode` guard, so vanilla also accepts a
    /// client-sent 100 and teleports the NPC server-side — a deliberate
    /// hardening deviation (the codec/decoder never produce it as C2s).
    pub const NPC_PORTAL_TELEPORT: u8 = 100;
    /// `101 UpdateTowerShieldStrengths` (W4-g50, S1-I-4): four ushorts
    /// Solar/Vortex/Nebula/Stardust (`MessageID.cs:216`,
    /// `NetMessage.cs:1371-1376`, `MessageBuffer.cs:3611-3651`,
    /// host→client only).
    pub const TOWER_SHIELDS: u8 = 101;
    /// `102 NebulaLevelupRequest` (W4-g50, S1-I-4): `(byte)` picker,
    /// `(ushort)` buffType, picker-centre Vector2 (`MessageID.cs:218`,
    /// `NetMessage.cs:1377-1382`, `MessageBuffer.cs:3652-3706`). Both
    /// directions — the host forces the id and relays.
    pub const NEBULA_LEVELUP_REQUEST: u8 = 102;
    /// `103 MoonlordHorror` (W4-g50, S1-I-4): the two NPC statics as raw
    /// ints, MaxMoonLordCountdown then MoonLordCountdown (`MessageID.cs:220`,
    /// `NetMessage.cs:1383-1386`, `MessageBuffer.cs:3708-3714`,
    /// host→client only).
    pub const MOONLORD_COUNTDOWN: u8 = 103;
    /// `104 ShopOverride` (W4-g50, S1-I-4): `(byte)` slot, `(short)` type,
    /// `(float)` stack, `(byte)` prefix, `(int)` value, BitsByte buyOnce —
    /// the 1.4.6.2 **writer** shape (`NetMessage.cs:1417-1424`, 13 bytes).
    /// Its reader (`MessageBuffer.cs:3811-3831`) reads the stack as a
    /// `(short)` (11 bytes); the codec's decoder accepts both shapes by
    /// remaining length. Host→client only.
    pub const SHOP_OVERRIDE: u8 = 104;
    /// `105 GemLockToggle` (W4-g50, S1-I-4): `(short)x, (short)y, (bool)on`
    /// (`MessageID.cs:224`, `NetMessage.cs:1395-1399`,
    /// `MessageBuffer.cs:3736-3741`, client→host only).
    pub const GEM_LOCK_TOGGLE: u8 = 105;
    /// `106 PoofOfSmoke` (W4-g50, S1-I-4): one uint — the HalfVector2
    /// PackedValue (`MessageID.cs:226`, `NetMessage.cs:1430-1432`,
    /// `MessageBuffer.cs:3742-3751`, host→client only).
    pub const POOF_OF_SMOKE: u8 = 106;
    /// `107 SmartTextMessage` (W4-g50, S1-I-4): RGB + NetworkText +
    /// `(short)` WidthLimit (`MessageID.cs:228`, `NetMessage.cs:769-774`,
    /// `MessageBuffer.cs:3752-3757`, host→client only).
    pub const SMART_TEXT: u8 = 107;
    /// `108 WiredCannonShot` (W4-g50, S1-I-4): `(short)` damage, float
    /// knockback, `(short)` x/y/angle/ammo, `(byte)` owner
    /// (`MessageID.cs:230`, `NetMessage.cs:1403-1411`,
    /// `MessageBuffer.cs:3758-3773`, host→client only, addressed to the owner).
    pub const WIRED_CANNON_SHOT: u8 = 108;
    /// `109 MassWireOperation` (W4-g50, S1-I-4): four `(short)`s + `(byte)`
    /// tool mode (`MessageID.cs:232`, `NetMessage.cs:1442-1448`,
    /// `MessageBuffer.cs:3876-3890`, client→host only).
    pub const MASS_WIRE_OPERATION: u8 = 109;
    /// `110 MassWireOperationPay` (W4-g50, S1-I-4): `(short)` item type,
    /// `(short)` count, `(byte)` player (`MessageID.cs:234`,
    /// `NetMessage.cs:1449-1453`, `MessageBuffer.cs:3891-3910`,
    /// host→client only, addressed to the billed player).
    pub const MASS_WIRE_OPERATION_PAY: u8 = 110;
    /// `111 ToggleParty` (W4-g50, S1-I-4): no body (`MessageID.cs:236`,
    /// `BirthdayParty.cs:154`'s client ask, `MessageBuffer.cs:3809-3814`,
    /// client→host only).
    pub const TOGGLE_PARTY: u8 = 111;
    /// `112 SpecialFX` (W4-g50, S1-I-4): `(byte)` effect, `(int)` x/y,
    /// `(byte)` b4, `(short)` s5, `(byte)` b6 (`MessageID.cs:238`,
    /// `NetMessage.cs:1424-1431`, `MessageBuffer.cs:3815-3840`,
    /// host→client only).
    pub const SPECIAL_FX: u8 = 112;
    /// `113 CrystalInvasionStart` (W4-g50, S1-I-4): `(short)x, (short)y`
    /// (`MessageID.cs:240`, `NetMessage.cs:1432-1435`,
    /// `MessageBuffer.cs:3841-3854`, client→host only).
    pub const CRYSTAL_INVASION_START: u8 = 113;
    /// `114 CrystalInvasionWipeAllTheThingsss` (W4-g50, S1-I-4): no body
    /// (`MessageID.cs:242`, `DD2Event.cs:636`'s host broadcast,
    /// `MessageBuffer.cs:3855-3860`, host→client only).
    pub const CRYSTAL_INVASION_WIPE: u8 = 114;
    /// `116 CrystalInvasionSendWaitTime` (W4-g50, S1-I-4): one raw `(int)`
    /// (`MessageID.cs:246`, `NetMessage.cs:1436-1438`,
    /// `MessageBuffer.cs:3861-3866`, host→client only).
    pub const CRYSTAL_INVASION_WAIT: u8 = 116;
    /// `117 PlayerHurtV2` (W4-g50, S1-I-4): `(byte)` player, the death
    /// reason, `(short)` damage, `(byte)(dir+1)`, the crit/pvp BitsByte,
    /// `(sbyte)` cooldown (`MessageID.cs:248`, `NetMessage.cs:1439-1446`,
    /// `MessageBuffer.cs:3867-3886`). Both directions.
    pub const PLAYER_HURT_V2: u8 = 117;
    /// `118 PlayerDeathV2` (W4-g50, S1-I-4): `(byte)` player, the death
    /// reason, `(short)` damage, `(byte)(dir+1)`, the pvp BitsByte
    /// (`MessageID.cs:250`, `NetMessage.cs:1447-1453`,
    /// `MessageBuffer.cs:3887-3904`). Both directions.
    pub const PLAYER_DEATH_V2: u8 = 118;
    /// `120 Emoji` (W4-g50, S1-I-4): `(byte)` player, `(byte)` emote id
    /// (`MessageID.cs:254`, `NetMessage.cs:1454-1457`,
    /// `MessageBuffer.cs:3905-3919`, client→host only).
    pub const EMOJI: u8 = 120;
    /// `83 Unused83` (W4-g50, S1-I-4): deprecated (`MessageID.cs:179-180`,
    /// `[Old]`), no writer arm; the reader's ignore group
    /// (`MessageBuffer.cs:4643-4650`, with 15/25/26/44/67/93).
    pub const UNUSED_83: u8 = 83;
    /// `85 QuickStackChests` (W4-g50, S1-I-4): the client's quick-stack ask —
    /// `(int)` slot count + `(short)` slot ids + `(byte)` smartStack
    /// (`MessageID.cs:184`, `NetMessage.cs:1205-1210`,
    /// `MessageBuffer.cs:3261-3266`); the host's answer is the blocked-chest
    /// list (`NetMessage.cs:1213`, `MessageBuffer.cs:3267-3270`).
    pub const QUICK_STACK_CHESTS: u8 = 85;
    /// `94 DevCommands` (W4-g50, S1-I-4): `string` command + `(int)` number +
    /// `(float)` number2 + `(float)` number3 (`MessageID.cs:202`,
    /// `NetMessage.cs:1327-1332`, `MessageBuffer.cs:3463-3518`). Both
    /// directions — the debug-command sync (`DebugOptions.SyncToJoiningPlayer`).
    pub const DEV_COMMANDS: u8 = 94;
    pub const PLAYER_STATE: u8 = 13; // NetMessage.cs:446-513 / MessageBuffer.cs:952-1059
    pub const ITEM_DROP: u8 = 21; // NetMessage.cs:646-669 / MessageBuffer.cs:1445-1535
    pub const ITEM_OWNER: u8 = 22; // NetMessage.cs:675-685 / MessageBuffer.cs:1552-1562
    /// `34 ChestUpdates` (S1-I-1 wave I): the chest/dresser/piggy-bank
    /// place/destroy relay (`NetMessage.cs:913-927`,
    /// `MessageBuffer.cs:1984-2158`; the client send sites
    /// `Player.cs:53787-53795`).
    pub const CHEST_UPDATES: u8 = 34;
    // (`35 PLAYER_HEAL` / `36 PLAYER_ZONE` are the W4-d96 constants below —
    // keep-one dedupe at the g48 merge, d96/d98 both landed them.)
    pub const ITEM_DEAD: u8 = 151; // NetMessage.cs:671-674 / MessageBuffer.cs:1537-1550
    pub const NPC_INFO: u8 = 23; // NetMessage.cs:686-748 / MessageBuffer.cs:1563-1704
    /// `70 BugCatching` (`MessageID.cs:153`; the send site is
    /// `NPC.CatchNPC`, S1-P-i36): one `(short)` npc slot — the client's bug
    /// net caught it (`NPC.cs:79904`); the host converts
    /// (`MessageBuffer.cs:3184-3193`, `NetMessage.cs:1135-1137`).
    pub const CATCH_NPC: u8 = 70;
    /// `71 BugReleasing` (`MessageID.cs:155`; the send site is
    /// `NPC.ReleaseNPC`, S1-P-i36): `(int)x, (int)y, (short)type, (byte)style`
    /// — a client released a captured critter (`NPC.cs:80111`); the host
    /// spawns (`MessageBuffer.cs:3194-3203`, `NetMessage.cs:1138-1143`).
    pub const RELEASE_NPC: u8 = 71;
    /// `97` — `AchievementsHelper.NotifyNPCKilled`'s per-player fan-out
    /// (`AchievementsHelper.cs:210-216`, `NetMessage.cs:1347-1349`): one
    /// `(short)npcNetId`, read only at `netMode == 1`
    /// (`MessageBuffer.cs:3558-3563`).
    pub const NPC_KILLED: u8 = 97;
    /// `98` — `AchievementsHelper.NotifyProgressionEvent`'s host broadcast
    /// (`AchievementsHelper.cs:227-237`, `NetMessage.cs:1350-1352`): one
    /// `(short)eventID`, read only at `netMode == 1`
    /// (`MessageBuffer.cs:3564-3569`).
    pub const PROGRESSION_EVENT: u8 = 98;

    // ---- S1-I-1 wave A: the join bundle's missing ids ----
    // The `SyncConnectedPlayer`/`SyncOnePlayer`/`SendNPCHousesAndTravelShop`/
    // `SendAnglerQuest`/`SendCreditsRollRemainingTimeToPlayer`/
    // `SendAllMarkersToPlayer` push (`NetMessage.cs:2806-2822`, `:2885-2968`,
    // `:2824-2852`). Bodies + codecs only; the send-path fan-out is S1-I-4.
    pub const TOGGLE_PVP: u8 = 30; // MessageID.cs:71 / NetMessage.cs:856-859 / MessageBuffer.cs:1851-1867
    /// `42 Unknown42` (`MessageID.cs:95`) — the mana sync
    /// (`NetMessage.cs:961-965`, `MessageBuffer.cs:2290-2306`).
    pub const PLAYER_MANA: u8 = 42;
    pub const TEAM_CHANGE: u8 = 45; // MessageID.cs:102 / NetMessage.cs:979-983 / MessageBuffer.cs:2325-2364
    /// `60 Unknown60` (`MessageID.cs:133`) — the NPC household banner
    /// (`NetMessage.cs:1067-1072`, `MessageBuffer.cs:2695-2739`; sent by
    /// `SendNPCHousesAndTravelShop`, `NetMessage.cs:2845`).
    pub const NPC_HOUSE: u8 = 60;
    /// `56 UniqueTownNPCInfoSyncRequest` (`MessageID.cs:125`) — the town NPC's
    /// given name + variation (`NetMessage.cs:1046-1053`,
    /// `MessageBuffer.cs:2612-2630`). W4-g49 (transplanted from W4-d92).
    pub const UNIQUE_TOWN_NPC_INFO: u8 = 56;
    /// `61 SpawnBossUseLicenseStartEvent` (`MessageID.cs:135`) — a boss/event
    /// summon (`NetMessage.cs:1073-1076`, `MessageBuffer.cs:2740-2878`).
    /// W4-g49 (transplanted from W4-d99).
    pub const SPAWN_BOSS_EVENT: u8 = 61;
    /// `63 SyncTilePaintOrCoating` (`MessageID.cs:139`) — a tile paint/coat
    /// (`NetMessage.cs:1081-1087`, `MessageBuffer.cs:2909-2928`). W4-g49
    /// (transplanted from W4-d90).
    pub const TILE_PAINT: u8 = 63;
    /// `64 SyncWallPaintOrCoating` (`MessageID.cs:141`) — a wall paint/coat
    /// (`NetMessage.cs:1081-1087`, `MessageBuffer.cs:2929-2948`). W4-g49.
    pub const WALL_PAINT: u8 = 64;
    /// `65 TeleportEntity` (`MessageID.cs:143`) — a player/NPC teleport
    /// (`NetMessage.cs:1098-1119`, `MessageBuffer.cs:3031-3066`). W4-g49
    /// (transplanted from W4-d99).
    pub const TELEPORT_ENTITY: u8 = 65;
    /// `66 Unknown66` (`MessageID.cs:145`) — the Moon Leech Clot's owner heal
    /// (`NetMessage.cs:1120-1123`, `MessageBuffer.cs:3118-3137`). W4-g49
    /// (transplanted from W4-d94).
    pub const HEAL_PLAYER: u8 = 66;
    /// `68 Unknown68` (`MessageID.cs:149`) — the client's UUID string
    /// (`NetMessage.cs:1124-1126`, `MessageBuffer.cs:3138-3140`). W4-g49
    /// (transplanted from W4-d95).
    pub const CLIENT_UUID: u8 = 68;
    /// `73 RequestTeleportationByServer` (`MessageID.cs:159`) — a conch/potion/
    /// shellphone teleport request (`NetMessage.cs:1142-1144`,
    /// `MessageBuffer.cs:3127-3146`). W4-g49 (transplanted from W4-d99).
    pub const REQUEST_TELEPORT: u8 = 73;
    /// `75 AnglerQuestFinished` (`MessageID.cs:163`) — no body either side
    /// (`MessageBuffer.cs:3154-3163` adds the sender's name on the host).
    /// W4-g49 (transplanted from W4-d99).
    pub const ANGLER_QUEST_FINISHED: u8 = 75;
    /// `77 TemporaryAnimation` (`MessageID.cs:167`) — a temporary tile
    /// animation (`NetMessage.cs:1167-1172`, `MessageBuffer.cs:3183-3185`).
    /// W4-g49 (transplanted from W4-d99).
    pub const TEMPORARY_ANIMATION: u8 = 77;
    /// `78 InvasionProgressReport` (`MessageID.cs:169`) — the invasion/moon/
    /// DD2 progress bar (`NetMessage.cs:1160-1165`,
    /// `MessageBuffer.cs:3186-3191`). W4-g49 (transplanted from W4-d99).
    pub const INVASION_PROGRESS: u8 = 78;
    pub const TRAVEL_SHOP: u8 = 72; // MessageID.cs:157 / NetMessage.cs:1134-1141 / MessageBuffer.cs:3118-3126
    pub const ANGLER_QUEST: u8 = 74; // MessageID.cs:161 / NetMessage.cs:1145-1148 / MessageBuffer.cs:3147-3153
    pub const REVENGE_MARKER: u8 = 126; // MessageID.cs:266 / NetMessage.cs:1515-1517 / MessageBuffer.cs:4043-4048
    pub const DEAD_PLAYER: u8 = 135; // MessageID.cs:284 / NetMessage.cs:1569-1571 / MessageBuffer.cs:4195-4203
    /// `140 SetMiscEventValues` (`MessageID.cs:294`) — kind 0 is the credits
    /// roll's remaining time (`NetMessage.cs:1591-1594`,
    /// `CreditsRollEvent.cs:27-33`, `MessageBuffer.cs:4238-4249`); kinds 1/2
    /// are the client's town-slime transform requests (`NPC.cs:19164`/
    /// `:19140`). W4-g51 wired kind 0 (the world field + the join push) and
    /// the host's kind 1/2 unlock gates; the Transform halves park with the
    /// unported town-slime kinds.
    pub const MISC_EVENT_VALUES: u8 = 140;
    pub const PROJECTILE_TRACKERS: u8 = 142; // MessageID.cs:298 / NetMessage.cs:1603-1610 / MessageBuffer.cs:4282-4297
    pub const SYNC_LOADOUT: u8 = 147; // MessageID.cs:308 / NetMessage.cs:1660-1664 / MessageBuffer.cs:4434-4449
    /// `157 TeamChangeFromUI` (`MessageID.cs:328`) — the writer shares 45's
    /// case (`NetMessage.cs:970-974`) so the body is the same `TeamChange`;
    /// the reader adds the team-spawn tail (`MessageBuffer.cs:2355-2363`:
    /// `teamBasedSpawnsSeed` + an extra spawn point → `CheckSection` +
    /// `158 ExtraSpawnSectionLoaded`).
    /// Alias of `TEAM_CHANGE_FROM_UI` — one wire id, two port names; the decode
    /// arm returns the canonical `TeamChangeFromUi` variant.
    pub const TEAM_CHANGE_UI: u8 = TEAM_CHANGE_FROM_UI;

    // ---- S1-I-1 wave E: the event/misc tail (W4-d99) ----
    // The census after the d89-d98 lanes' named regions: the weather-adjacent
    // 51 MiscDataSync (sundial/moondial; the slime rain itself rides 61's
    // -19), the invasion/event ids 61/78/112/113/114/116/143, the moon/lunar
    // 103, the teleport family 65/73/96 (+ module 8's pylon body in
    // `netmodules.rs`), and the misc leftovers 75/77/127/141.
    // Bodies + codecs only; the apply/relay arms and send fan-out stay
    // S1-I-4. Coordination corrections to the first census draft: 95
    // MurderSomeoneElsesPortal rides d93 (`112e3c99`); 100/101/106 (NPC
    // portal teleport / tower shields / smoke poof) ride d94 (`68f4713d`,
    // `de1d2b82`) — their constants and bodies land there, not here. 96's
    // player twin is claimed by NO in-flight player lane (d96/d97's
    // research/17 census leaves 84-96 NOT-FOUND; full remote-branch sweep
    // 2026-11-20 found no other claim), so the event lane takes it beside
    // the rest of the portal family. Not taken (other d-lanes' regions):
    // 17/19/63/64/79/86/87/89/105/108/109/110/121-125/133/149/156 tile
    // edit+entities+wiring (d95), 18/57/136/158/159 clock+world sync (d90),
    // 34/35/39/41/52/85/88/90/104/130/131/146/160 items+containers+shops
    // (d98), 36/43/55/62/66/84/99/102/115/117/118/120/134/150 player
    // (d96/97), 56/92/137/153 NPC (d91/92), 81/91/107/119 combat text+emote
    // bubbles+chat (UI lanes), 68/139/161/162 join/lobby (d89), 94 dev
    // commands, 128 golf, 132 sounds (c-lanes), 157 team tail (d96/97).
    pub const REMOVE_REVENGE_MARKER: u8 = 127; // MessageID.cs:268 / NetMessage.cs:1518-1520 / MessageBuffer.cs:4049-4057
    pub const LUCY_POPUP: u8 = 141; // MessageID.cs:296 / NetMessage.cs:1595-1602 / MessageBuffer.cs:4265-4281
    pub const CRYSTAL_INVASION_SKIP: u8 = 143; // MessageID.cs:300 — no body (MessageBuffer.cs:4298-4303)
    // ---- W4-d97 (S1-I-1 player-family SECOND half): the high-region ids ----
    // Census: the player-family set claimed after the d89-d96 lanes —
    // 36/43/55/62/66/84/99/102/115/117/118/120/134/150 (+ the 157 team tail).
    // Minus c27's entity-state tier 18/36/41/43/51/55/62/84, minus d94's
    // 66/99/115 (projectile support) and d96's 35/40 (low region), the second
    // half is 102/117/118/120/134/150/157. Bodies + codecs only; the
    // dispatcher apply/relay arms stay parked (S1-I-4).
    /// `134 UpdatePlayerLuckFactors` (`MessageID.cs:282`) — `(byte)` player,
    /// `(int)` ladyBugLuckTimeLeft, `(float)` torchLuck, `(byte)` luckPotion,
    /// `(bool)` HasGardenGnomeNearby, `(bool)` brokenMirrorBadLuck,
    /// `(float)` equipmentBasedLuckBonus, `(float)` coinLuck,
    /// `(byte)` kiteLuckLevel (`NetMessage.cs:1555-1567`). The client send
    /// site is `Player.UpdateLuck`'s `luckNeedsSync` latch
    /// (`Player.cs:29045-29048`); the host applies all eight fields +
    /// `RecalculateLuck` and relays (`MessageBuffer.cs:4164-4193`).
    pub const UPDATE_PLAYER_LUCK_FACTORS: u8 = 134;
    /// `150 SpectatePlayer` (`MessageID.cs:314`) — `(byte)` player,
    /// `(short)` target (-1 stops spectating, `NetMessage.cs:1639-1642`;
    /// send sites `Player.SetOrRequestSpectating`, `Player.cs:17252`/`:17271`).
    /// The host runs `SetOrRequestSpectating` for a real target, else clears
    /// `spectating` to -1 and relays the stop (`MessageBuffer.cs:4361-4384`);
    /// the client only applies a peer's value (or its own stop, `:4380-4383`).
    pub const SPECTATE_PLAYER: u8 = 150;
    /// `157 TeamChangeFromUI` (`MessageID.cs:328`) — the team-UI click's
    /// send (`Main.cs:42763-42766`), sharing 45's body verbatim:
    /// `(byte)` player, `(byte)Player.team` (`NetMessage.cs:970-974`'s
    /// `case 45: case 157:` fall-through). The reader is the shared
    /// `case 45: case 157:` arm (`MessageBuffer.cs:2325-2364`): the host
    /// relays as **45** (`:2342`) plus the team chat fan-out (`:2343-2354`),
    /// and only 157 adds the team-based-spawns tail — an extra spawn point
    /// triggers `CheckSection` + `SendData(158)` (`:2355-2363`).
    pub const TEAM_CHANGE_FROM_UI: u8 = 157;
    // ---- S1-I-1 wave D94: the projectile family's support ids (2nd half) ----
    // The projectile-driven messages outside the 27/29 state sync (d93's
    // first half): the Moon Leech heal (66), the minion target pair (99/115),
    // the NPC portal teleport (100), the tower shields (101), the smoke poof
    // (106) and the cannon redirect (108). Bodies + codecs only; the
    // apply/relay arms are S1-I-4. Census vs MessageID.cs: d93 landed
    // 27/28/29/95; 142 SyncProjectileTrackers already rides the wave-A block
    // above; the portal-teleport player twin (96) is the player half's.
    // ---- S1-I-1 wave B: the world-sync region (section send / tile square /
    // spawn tile), census against `MessageID.cs` — bodies + codecs only, the
    // dispatcher apply/relay arms and the send fan-out are S1-I-4. ----
    /// `17 TileManipulation` (`MessageID.cs:43`) — the single-tile edit,
    /// still live: writer `NetMessage.cs:524-530`, reader
    /// `MessageBuffer.cs:1119-1288` (host relay `:1285`, the `20` fallback
    /// `SendTileSquare(-1, x, y, 5)` when a placement survives, `:1281`).
    /// research/17 called it superseded by 20 — wrong, both are sent; the
    /// port's `C2s::Edit`/`S2c::Edit` stand-ins ride this body (AUDIT
    /// a14-n01-3).
    pub const TILE_EDIT: u8 = 17;
    /// `11 TileFrameSection` (`MessageID.cs:29-30`) — marked deprecated and
    /// never sent (`grep SendData(11` = 0 sites), but `GetData` still reads
    /// it at `netMode == 1` (`MessageBuffer.cs:942-947` →
    /// `WorldGen.SectionTileFrame`, `WorldGen.cs:80343`): four `short`s.
    pub const TILE_FRAME_SECTION: u8 = 11;
    pub const TILE_PICKING: u8 = 125; // MessageID.cs:264 / NetMessage.cs:1539-1544 / MessageBuffer.cs:4126-4145
    /// `158 ExtraSpawnSectionLoaded` (`MessageID.cs:330`) — the team-swap
    /// respawn after the extra spawn section streamed in
    /// (`NetMessage.cs:1695-1697`; reader `MessageBuffer.cs:4556-4562`
    /// calls `Spawn(PlayerSpawnContext.TeamSwap)`).
    pub const EXTRA_SPAWN_LOADED: u8 = 158;
    /// `159 RequestSection` (`MessageID.cs:332`) — the client asks for a
    /// section (`NetMessage.cs:1698-1701` writes `short`s; the reader reads
    /// `ushort`s, `MessageBuffer.cs:4563-4570` → `SendSection`). The port
    /// streams unrequested (`host_stream_sections`); this is the body for
    /// the on-request path.
    pub const SECTION_REQUEST: u8 = 159;

    // ---- S1-I-1 wave B (W4-d92): the NPC family's SECOND half ----
    // Census: the NPC-family ids whose body centres on `Main.npc` / the NPC
    // statics / the NPC shop / the NPC smoke, minus c27's entity-state tier
    // (18/36/41/43/51/55/62/84), wave A's 60/72/74 and the already-ported
    // 23/28/53/54/70/71/97/98 and the lanes' claimed tails (d96 took 35/40,
    // d99 took 61/65/78/100/101/103/106/112): 56/92 remain — batch 1 landed
    // 130/131/136/137/153/162, batch 2 lands 56 (this id) + 92. Bodies +
    // codecs only; the apply/relay arms and the send fan-out are S1-I-4.
    /// `130 FishOutNPC` (`MessageID.cs:274`) — a client fished an NPC out:
    /// `(ushort)` tile x, `(ushort)` tile y, `(short)` type
    /// (`NetMessage.cs:1528-1532`); the host spawns it
    /// (`MessageBuffer.cs:4086-4121`, the 682 town-slime unlock at
    /// `:4095-4103`); sent at `Player.cs:52423-52426` (`netMode == 1`).
    pub const FISH_OUT_NPC: u8 = 130;
    /// `131 TamperWithNPC` (`MessageID.cs:276`) — `(ushort)` npc slot,
    /// `(byte)` kind; kind 1 adds `(int)` immune time + `(short)` fromWho
    /// (`NetMessage.cs:1533-1541`); the client applies `GetImmuneTime`
    /// (`MessageBuffer.cs:4122-4133`); sent at `WorldGen.cs:48373-48376`
    /// (the 485 statue-break 582 spawns).
    pub const TAMPER_WITH_NPC: u8 = 131;
    /// `132 PlayLegacySound` (`MessageID.cs:278`) — `NetSoundInfo`:
    /// `Vector2` position, `(ushort)` sound index, the gated
    /// `(int)` style / `(float)` volume / `(float)` pitch
    /// (`NetMessage.cs:21-52`, `:1542-1544`); the client plays it
    /// (`MessageBuffer.cs:4134-4146`), the host ignores it. L7-9.
    pub const PLAY_LEGACY_SOUND: u8 = 132;
    /// `136 SyncCavernMonsterType` (`MessageID.cs:286`) — the 2×3
    /// `NPC.cavernMonsterType` grid as six `(ushort)`s, row-major
    /// (`NetMessage.cs:1572-1582`, `NPC.cs:6585`/`:95268`); the client
    /// stores it (`MessageBuffer.cs:4204-4218`); the join push is
    /// `MessageBuffer.cs:870`.
    pub const CAVERN_MONSTER_TYPES: u8 = 136;
    /// `137 RequestNPCBuffRemoval` (`MessageID.cs:288`) — `(short)` npc +
    /// `(ushort)` buff type (`NetMessage.cs:1583-1586`); the host runs
    /// `RequestBuffRemoval` behind the slot range gate
    /// (`MessageBuffer.cs:4219-4229`); sent at `NPC.cs:89995-89998`
    /// (`netMode == 1`, the `CanBeRemovedByNetMessage` gate `:89987`).
    pub const NPC_BUFF_REMOVAL_REQUEST: u8 = 137;
    /// `153 NPCDebuffDamage` (`MessageID.cs:320`) — `(byte)` npc slot +
    /// `(short)` damage (`NetMessage.cs:1682-1685`); both sides apply
    /// `GetHurtByDebuff` and the host relays (`MessageBuffer.cs:4514-4524`,
    /// `NPC.cs:91864-91888`); the only send sites are host-side
    /// (`NPC.cs:91853-91860`, the electric-eel 60-tick/50-damage pulse).
    pub const NPC_DEBUFF_DAMAGE: u8 = 153;
    /// `162 DamageNPCAck` (`MessageID.cs:338`) — NO body: `SendData` has no
    /// case 162, the frame is the bare id; the host fires it at the HEAD of
    /// the `28` strike arm (`MessageBuffer.cs:1843-1846`) and the client
    /// pops `NPC.pendingDamages[0]` (`MessageBuffer.cs:1894-1899`,
    /// `NPC.AckDamage`, `NPC.cs:90703-90713`).
    pub const NPC_STRIKE_ACK: u8 = 162;
    // ---- W4-c27: the entity-state ids (apply/relay arms land with them) ----
    pub const SET_TIME: u8 = 18; // MessageID.cs:45 / NetMessage.cs:537-542 / MessageBuffer.cs:1342-1350
    pub const ITEM_ANIM: u8 = 41; // MessageID.cs:93 ItemRotationAndAnimation / NetMessage.cs:964-969 / MessageBuffer.cs:2344-2362
    pub const MANA_EFFECT: u8 = 43; // MessageID.cs:97 / NetMessage.cs:975-978 / MessageBuffer.cs:2380-2397
    pub const ADD_PLAYER_BUFF_PVP: u8 = 55; // MessageID.cs:123 / NetMessage.cs:1041-1045 / MessageBuffer.cs:2594-2611
    pub const SYNC_DODGE: u8 = 62; // MessageID.cs:137 / NetMessage.cs:1087-1090 / MessageBuffer.cs:2961-2990
    // ---- S1-I-1 wave B: the world-sync region (section send / tile square /
    // spawn tile), census against `MessageID.cs` — bodies + codecs only, the
    // dispatcher apply/relay arms and the send fan-out are S1-I-4. ----
    // `11 TILE_FRAME_SECTION` is the W4-d89 constant below (keep-one dedupe
    // at the g48 merge — d89/d90 both landed the id).

    // ---- S1-I-1 wave B (W4-d89): the join/lobby 1-16 region census ----
    // Every id 1..=16 now has a constant; the two the wave-A census missed:
    /// `15 Unknown15` (`MessageID.cs:38-39`, `[Old("Deprecated.")]`): no
    /// writer arm; the reader's deprecated group (`MessageBuffer.cs:4483-
    /// 4490`, with 25/26/44/67/83/93) accepts and ignores it.
    pub const UNKNOWN_15: u8 = 15;

    // ---- S1-I-1 projectile-family first half (W4-d93) ----
    // Census vs the C# table: 27/28/29 already had ids + bodies (M6-NET);
    // 29's C2s body now carries the Vector2 verbatim (it used to hardcode
    // NaN); 95 was NOT-FOUND and lands here. The NPC-side 28 arms belong to
    // the NPC half (W4-d91/d92); the minion/portal-teleport ids (99/100/115)
    // are the second half (W4-d94).
    /// `128 LandGolfBallInCup` (`MessageID.cs:270`) — a client's golf ball
    /// (a projectile) dropped into a cup: `(byte)owner + (ushort)hitX +
    /// (ushort)hitY + (ushort)numberOfHits + (ushort)ballType`
    /// (`NetMessage.cs:1521-1527`, sent by `GolfHelper.ContactListener.
    /// PutBallInCup` at `netMode == 1`, `GolfHelper.cs:107-110`). The host
    /// relays it to the others (`MessageBuffer.cs:4058-4074`, the
    /// `ignoreClient = owner` resend); the client runs the cup text/effects
    /// (`PutBallInCup_TextAndEffects`, the golf FX of M4-GOLF-1).
    pub const GOLF_BALL_IN_CUP: u8 = 128;

    // ---- S1-I-1 wave B (W4-d89): the join/lobby 1-16 region census ----
    // Every id 1..=16 now has a constant; the two the wave-A census missed:

    // ---- S1-I-1 wave D94: the projectile family's support ids (2nd half) ----
    // The projectile-driven messages outside the 27/29 state sync (d93's
    // first half): the Moon Leech heal (66), the minion target pair (99/115),
    // the NPC portal teleport (100), the tower shields (101), the smoke poof
    // (106) and the cannon redirect (108). Bodies + codecs only; the
    // apply/relay arms are S1-I-4. Census vs MessageID.cs: d93 landed
    // 27/28/29/95; 142 SyncProjectileTrackers already rides the wave-A block
    // above; the portal-teleport player twin (96) is the player half's.

    // ---- S1-I-1 wave d95: the tile-edit region's UUID/emote pair ----
    // Census (2026-11-20): 19 ToggleDoorState is wave B's (d90, `DOOR_TOGGLE`);
    // 20 AreaTileChange (`SECTION_RANGE`, the tile-square codec), 21 SyncItem
    // (`ITEM_DROP`) and 69 ChestName (`CHEST_NAME`) were already ported. The
    // region's remaining ids are 68 and 91.

    // ---- W4-d96 (S1-I-1 player-family first half): the low-region ids ----
    // The census + the d96/d97/c27 lane split live in
    // `docs/research/17-netcode.md` ("W4 player-family census"). Bodies +
    // codecs only; the dispatcher apply/relay arms stay parked (S1-I-4).
    /// `35 PlayerHeal` (`MessageID.cs:81`) — the heal combat-text relay
    /// (`NetMessage.cs:937-940`, `MessageBuffer.cs:2235-2252`; the send site
    /// is `Player.HealEffect`, `Player.cs:4522-4529`).
    pub const PLAYER_HEAL: u8 = 35;
    /// `40 SyncTalkNPC` (`MessageID.cs:91`) — which NPC a player talks to
    /// (`NetMessage.cs:960-963`, `MessageBuffer.cs:2329-2343`;
    /// `Player.SetTalkNPC`, `Player.cs:4375`).
    pub const TALK_NPC: u8 = 40;
    /// `36 SyncPlayerZone` (`MessageID.cs:83`) — the five zone BitsBytes plus
    /// the town-NPC count (`NetMessage.cs:941-952`,
    /// `MessageBuffer.cs:2253-2277`; the send sites are the zone-change test
    /// `Main.cs:17634` and the 900-tick heartbeat `:64533`).
    pub const PLAYER_ZONE: u8 = 36;

    // ---- W4-g49: the F21-TAIL apply ids (codecs transplanted byte-verbatim
    // from origin/task/W4-f21-net-ids-verify-tail 5274a097, batches 3/4/5/7) ----
    /// `57 Unknown57` (`MessageID.cs:127`) — the world-evil census push:
    /// writer `NetMessage.cs:1054-1058` (`WorldGen.tGood/tEvil/tBlood`,
    /// three `byte`s, `WorldGen.cs:4180-4184`); reader
    /// `MessageBuffer.cs:2631-2638` is client-only. Sends: the join push
    /// (`MessageBuffer.cs:867`) + `WorldGen.cs:71173` — S2c-only.
    pub const WORLD_EVIL_BYTES: u8 = 57;
    /// `58 InstrumentSound` (`MessageID.cs:129`) — writer
    /// `NetMessage.cs:1059-1062` (`(byte)player + float pitch`); reader
    /// `MessageBuffer.cs:2639-2681`: the host forces the id to the sender
    /// and relays, the client plays the held instrument's sound
    /// (`Player.cs:46544`/`:46573`/`:46587`/`:46602`/`:46622` send sites).
    pub const INSTRUMENT_SOUND: u8 = 58;
    /// `76 QuestsCountSync` (`MessageID.cs:165`) — writer
    /// `NetMessage.cs:1149-1153` (`(byte)player + int anglerQuestsFinished
    /// + int golferScoreAccumulated`); reader
    /// `MessageBuffer.cs:3164-3182`: the host forces the id to the sender
    /// and relays (`:3178`, the only live send site), the client stores a
    /// peer's counts when `id != myPlayer || ServerSideCharacter`.
    pub const QUESTS_COUNT_SYNC: u8 = 76;
    /// `79 PlaceObject` (`MessageID.cs:171`) — writer
    /// `NetMessage.cs:1166-1174`, reader `MessageBuffer.cs:3192-3215`
    /// (host spam count + `InWorld(…, 10)` + section-sent gate, then
    /// `WorldGen.PlaceObject` + `SendObjectPlacement` relay).
    /// `SendObjectPlacement` (`NetMessage.cs:2573-2588`) sends it BOTH
    /// ways: client placement asks (`Player.cs:40147`/`:45819`,
    /// `Projectile.cs:25356`) and the host's placement relay.
    pub const PLACE_OBJECT: u8 = 79;
    /// `44 Unknown44` (`MessageID.cs:99-100`, `[Old("Deprecated.")]`) — no
    /// writer arm, no body; the same reader ignore group
    /// (`MessageBuffer.cs:4483-4490`). d96's census row confirms it dead.
    pub const UNKNOWN_44: u8 = 44;
    /// `48 LiquidUpdate` (`MessageID.cs:108-109`, `[Old("Deprecated. Use
    /// NetLiquidModule instead.")]`) — the per-tile liquid send still
    /// exists: writer `NetMessage.cs:987-995`, reader
    /// `MessageBuffer.cs:2407-2446` (host `SquareTileFrame` + a `48` re-push
    /// when the liquid drained to 0, `:2441`); `NetMessage.sendWater`
    /// (`:2778-2797`) is the send site. The port's liquid lane uses module
    /// 82; this is the verbatim legacy body.
    pub const LIQUID_UPDATE: u8 = 48;
    /// `52 LockAndUnlock` (`MessageID.cs:117`) — writer
    /// `NetMessage.cs:1014-1018` (`(byte)action + (short)x + (short)y`,
    /// the player id `number` is NOT written); reader
    /// `MessageBuffer.cs:2531-2564` runs on BOTH sides (the `netMode == 2`
    /// relay halves are host-only): kind 1 `Chest.Unlock`, 2
    /// `WorldGen.UnlockDoor`, 3 `Chest.Lock`, each host-relayed as `52` +
    /// `SendTileSquare(…, 2)`. All send sites are `netMode == 1`
    /// (`Player.cs:32813`/`:32832`/`:33197`/`:33218`/`:41660`); the host
    /// relay (`:2541`/`:2550`/`:2559`) gives the client an S2c read too.
    pub const LOCK_AND_UNLOCK: u8 = 52;
    /// `67 Unknown67` (`MessageID.cs:147`) — no writer arm, no body; the
    /// reader ignore group (`MessageBuffer.cs:4483-4490`). Note the accept
    /// gate (`:165`) does NOT whitelist it pre-spawn (93 is whitelisted
    /// there but still ignored by the reader group).
    pub const UNKNOWN_67: u8 = 67;
    // ---- S1-I-1 wave E: the event/misc tail (W4-d99) ----
    // The census after the d89-d98 lanes' named regions: the weather-adjacent
    // 51 MiscDataSync (sundial/moondial; the slime rain itself rides 61's
    // -19), the invasion/event ids 61/78/112/113/114/116/143, the moon/lunar
    // 103, the teleport family 65/73/96 (+ module 8's pylon body in
    // `netmodules.rs`), and the misc leftovers 75/77/127/141.
    // Bodies + codecs only; the apply/relay arms and send fan-out stay
    // S1-I-4. Coordination corrections to the first census draft: 95
    // MurderSomeoneElsesPortal rides d93 (`112e3c99`); 100/101/106 (NPC
    // portal teleport / tower shields / smoke poof) ride d94 (`68f4713d`,
    // `de1d2b82`) — their constants and bodies land there, not here. 96's
    // player twin is claimed by NO in-flight player lane (d96/d97's
    // research/17 census leaves 84-96 NOT-FOUND; full remote-branch sweep
    // 2026-11-20 found no other claim), so the event lane takes it beside
    // the rest of the portal family. Not taken (other d-lanes' regions):
    // 17/19/63/64/79/86/87/89/105/108/109/110/121-125/133/149/156 tile
    // edit+entities+wiring (d95), 18/57/136/158/159 clock+world sync (d90),
    // 34/35/39/41/52/85/88/90/104/130/131/146/160 items+containers+shops
    // (d98), 36/43/55/62/66/84/99/102/115/117/118/120/134/150 player
    // (d96/97), 56/92/137/153 NPC (d91/92), 81/91/107/119 combat text+emote
    // bubbles+chat (UI lanes), 68/139/161/162 join/lobby (d89), 94 dev
    // commands, 128 golf, 132 sounds (c-lanes), 157 team tail (d96/97).

    // ---- S1-I-1 projectile-family first half (W4-d93) ----
    // Census vs the C# table: 27/28/29 already had ids + bodies (M6-NET);
    // 29's C2s body now carries the Vector2 verbatim (it used to hardcode
    // NaN); 95 was NOT-FOUND and lands here. The NPC-side 28 arms belong to
    // the NPC half (W4-d91/d92); the minion/portal-teleport ids (99/100/115)
    // are the second half (W4-d94).

    // ---- W4-d97 (S1-I-1 player-family SECOND half): the high-region ids ----
    // Census: the player-family set claimed after the d89-d96 lanes —
    // 36/43/55/62/66/84/99/102/115/117/118/120/134/150 (+ the 157 team tail).
    // Minus c27's entity-state tier 18/36/41/43/51/55/62/84, minus d94's
    // 66/99/115 (projectile support) and d96's 35/40 (low region), the second
    // half is 102/117/118/120/134/150/157. Bodies + codecs only; the
    // dispatcher apply/relay arms stay parked (S1-I-4).

    /// `MessageID.Count` (`MessageID.cs:346`) — `GetData` drops every frame
    /// whose id reaches this value (`MessageBuffer.cs:140-143`) before the
    /// dispatcher runs, so no port frame may carry `id >= 166`.
    pub const MESSAGE_ID_COUNT: u8 = 166;

    // AUDIT a14-n01-3: the ad-hoc `INT_*` ids (201-205) are GONE. `GetData`'s
    // gate (`MessageBuffer.cs:140-143`, `MessageID.Count = 166`,
    // `MessageID.cs:346`) drops any id >= 166 outright, so those frames could
    // never be read by a reference peer. The port's internal event stand-ins
    // (`C2s::Edit`/`Pickup`, `S2c::Joined`/`Left`/`Time`/`Edit`) now ride
    // reference ids and bodies:
    //   `C2s::Edit`    -> `17` (`63`/`64` for the paint kinds 4-7),
    //   `C2s::Pickup`  -> `151` (the host arm of `MessageBuffer.cs:1589-1603`),
    //   `S2c::Joined`/`Left` -> `14` (`active` 1/0),
    //   `S2c::Time`    -> `18`,
    //   `S2c::Edit`    -> `17` (`63`/`64` for kinds 4-7).

    // ---- W4-g51 f21 cross-check: the SMALL apply arms lifted from the
    // W4-f21 tail census (origin/task/W4-f21-net-ids-verify-tail 5274a097).
    // The bodyless/ignore/small-store ids whose apply is self-contained.
    // The BIG ones (the TE families 121/122/123/124/133/149/156, the dryad
    // 144) landed in the FINAL phase below (the ANALYSIS status table).
    /// `129 FinishedConnectingToServer` (`MessageID.cs:272`) — NO writer
    /// case: `TrySendData(129, whoAmI)` (`MessageBuffer.cs:937`, the
    /// State-3→10 join arm) writes a bare frame. The reader is client-only
    /// (`MessageBuffer.cs:4075-4085`): the team re-push (`45` when
    /// `team > 0`), `FixUIScale`, `TrySetPreparationState(ProcessingData)`.
    /// S2c-only, bodyless.
    pub const FINISHED_CONNECTING: u8 = 129;
    /// `138 ClientSyncedInventory` (`MessageID.cs:290`) — NO writer case
    /// (`SendData(138)` at `Main.cs:17700`, after the inventory-sync sweep,
    /// writes a bare frame) and NO reader case: the frame falls to the
    /// `default` arm (`MessageBuffer.cs:4477-4482`), which only boots a
    /// State-0 sender and otherwise does nothing. C2s-only, bodyless.
    pub const CLIENT_SYNCED_INVENTORY: u8 = 138;
    /// `139 SetCountsAsHostForGameplay` (`MessageID.cs:292`) — writer
    /// `NetMessage.cs:1587-1590` (`(byte)player + (number2 == 1f)` bool),
    /// reader `MessageBuffer.cs:4230-4237` (`netMode != 2` →
    /// `Main.countsAsHostForGameplay[id] = flag`). Host send: the join
    /// arm's `DoesPlayerSlotCountAsAHost` push (`MessageBuffer.cs:934`).
    /// S2c-only.
    pub const COUNTS_AS_HOST: u8 = 139;
    /// `145 SyncItemsWithShimmerDeprecated` (`MessageID.cs:304`) — DEAD:
    /// no writer case, no reader case (the default arm drops it), zero send
    /// sites tree-wide. The shimmer item sync became `146 ShimmerActions`.
    /// Constant + census doc only (a frame with neither arm, unlike 24).
    pub const SHIMMER_ITEMS_DEPRECATED: u8 = 145;
    /// `146 ShimmerActions` (`MessageID.cs:306`) — writer
    /// `NetMessage.cs:1611-1623` (`(byte)kind` then kind 0: a Vector2;
    /// kind 1: a Vector2 + `(int)amount`), reader
    /// `MessageBuffer.cs:4310-4327` (client-only: kind 0
    /// `WorldItem.ShimmerEffect`, kind 1 `AddCoinLuck`). Host sends:
    /// `WorldItem.cs:1665` (the shimmer FX) + `:1716` (the coin luck).
    /// S2c-only.
    pub const SHIMMER_ACTIONS: u8 = 146;
    /// `148 SyncItemCannotBeTakenByEnemiesDeprecated` (`MessageID.cs:310`)
    /// — DEAD: no writer case, no reader case, zero send sites tree-wide.
    /// The enemy-grab lock became the `21` bit-3 tail. Constant + census
    /// doc only (neither arm, same dead shape as 145).
    pub const ITEM_ENEMY_LOCK_DEPRECATED: u8 = 148;
    /// `152 ItemUseSound` (`MessageID.cs:318`) — writer
    /// `NetMessage.cs:1643-1645` (`(byte)player` only), reader
    /// `MessageBuffer.cs:4386-4407` (host id-force + relay; client plays
    /// the peer's held item's `UseSound` at its Centre with
    /// `useSoundPitch`). Client send: `Player.cs:51692`. Both directions.
    pub const ITEM_USE_SOUND: u8 = 152;
    /// `160 ItemPosition` (`MessageID.cs:334`) — writer
    /// `NetMessage.cs:1702-1708` (`(short)slot + WriteVector2(position)`),
    /// reader `MessageBuffer.cs:4571-4578` (`netMode != 2` → the position
    /// snap). Host send: the section item sweep
    /// (`WorldItem.SyncItemsInSection`, `WorldItem.cs:1864`). S2c-only.
    pub const ITEM_POSITION: u8 = 160;
    /// `161 HostToken` (`MessageID.cs:336`) — writer
    /// `NetMessage.cs:1709-1711` (`text.ToString()` — a plain string),
    /// reader `MessageBuffer.cs:4579-4584` (host-only:
    /// `player.host = HostToken non-empty && == text`). Client send: the
    /// join push when `Netplay.HostToken` is set (`MessageBuffer.cs:298-301`).
    /// Gate-whitelisted pre-spawn (`:165`). C2s-only.
    pub const HOST_TOKEN: u8 = 161;
    /// `164 PlayerPlatformInfo` (`MessageID.cs:342`) — writer
    /// `NetMessage.cs:1759-1779` (`(byte)slot`, `(byte)PlatformId`, the
    /// PlayerId string, the PlatformName string on Nintendo, then the
    /// counts-as-host bool), reader `MessageBuffer.cs:4620-4635` (a host
    /// re-reads its own slot only; a client stores the `PlatformUser`).
    /// Sent by the client right after its `3 PlayerId` in the join burst
    /// (`MessageBuffer.cs:272-301`) and gate-whitelisted pre-spawn
    /// (`:166`, the `b != 164` escape).
    pub const PLAYER_PLATFORM_INFO: u8 = 164;
    /// `165 CustomServerAck` (`MessageID.cs:344`) — writer
    /// `NetMessage.cs:1712-1713` (`Write7BitEncodedInt(number)`), reader
    /// `MessageBuffer.cs:4585-4593`: only a client (`Main.netMode == 1`)
    /// relays it back with `TrySendData(165)`; a host reads and drops it.
    /// Only the custom-server handshake sends it.
    pub const CUSTOM_SERVER_ACK: u8 = 165;
    /// `163 ServerInfo` (`MessageID.cs:340`) — server-only writer
    /// `NetMessage.cs:1715-1757` (the listen port, world name, hostname,
    /// `(ushort)maxTilesX`, `HasCrimson`, `GameMode`, `(byte)maxNetPlayers`,
    /// the `(byte)` active-player count, an empty string, then the UPNP-mapped
    /// bool and — when mapped — the external address string + port int).
    /// Client-only reader `MessageBuffer.cs:4594-4618` (stores
    /// `Main.maxNetPlayers` + `ServerHasRemoteIP`/`ServerRemoteIP`/
    /// `ServerRemotePort`; a host peer simply re-sends it, `:4617`). Sent to
    /// the newly accepted slot right after `Activate` (`Netplay.cs:255-256`),
    /// and the `SendData` default fan-out bypasses the broadcast latch for it
    /// (`NetMessage.cs:1910`). The codec lives here (`S2c::ServerInfo`); the
    /// send rides `app/netglue.rs::send_server_info` right after the slot's
    /// `PlayerId` (`Netplay.cs:255-256`).
    pub const SERVER_INFO: u8 = 163;
    /// `121 TEDisplayDollDataSync` (`MessageID.cs:256`) — writer
    /// `NetMessage.cs:1458-1474` (byte player + int entityId + byte
    /// itemIndex + byte command + `WriteData`/`WriteDummySync`), reader
    /// `MessageBuffer.cs:3920-3941` (host id-force + relay; client
    /// `ReadData`). Both directions. W4-g51 FINAL.
    pub const TE_DISPLAY_DOLL_SYNC: u8 = 121;
    /// `122 RequestTileEntityInteraction` (`MessageID.cs:258`) — writer
    /// `NetMessage.cs:1475-1478` (int entityId + byte player; -1 clears),
    /// reader `MessageBuffer.cs:3942-3977` (host IsOccupied gate + relay;
    /// client Set/Clear anchor). Both directions. W4-g51 FINAL.
    pub const TE_INTERACTION_REQUEST: u8 = 122;
    /// `123 WeaponsRackTryPlacing` (`MessageID.cs:260`) — the exact 89
    /// body (`NetMessage.cs:1479-1488`, reader `MessageBuffer.cs:3978-3994`,
    /// host-only `TEWeaponsRack.TryPlacing`). Client send:
    /// `TEWeaponsRack.cs:212`. C2s-only. W4-g51 FINAL.
    pub const WEAPONS_RACK_TRY_PLACING: u8 = 123;
    /// `124 TEHatRackItemSync` (`MessageID.cs:262`) — writer
    /// `NetMessage.cs:1489-1508` (byte player + int entityId + byte slot
    /// with the DYE +2 fold, then `TEHatRack.WriteItem` — STACK BEFORE
    /// PREFIX), reader `MessageBuffer.cs:3995-4022` (host id-force +
    /// relay; client `ReadItem`). Both directions. W4-g51 FINAL.
    pub const TE_HAT_RACK_ITEM_SYNC: u8 = 124;
    /// `133 FoodPlatterTryPlacing` (`MessageID.cs:280`) — the exact 89
    /// body (`NetMessage.cs:1545-1554`, reader `MessageBuffer.cs:4147-4163`,
    /// host-only `TEFoodPlatter.TryPlacing`). Client send:
    /// `TEFoodPlatter.cs:133`. C2s-only. W4-g51 FINAL.
    pub const FOOD_PLATTER_TRY_PLACING: u8 = 133;
    /// `144 RequestQuestEffect` (`MessageID.cs:302`) — NO writer case:
    /// `SendData(144)` writes a bare frame (`Main.cs:40287`, the Stardew
    /// dryad bit). Reader `MessageBuffer.cs:4304-4309`: host-only
    /// `NPC.HaveDryadDoStardewAnimation` (`NPC.cs:19184-19229`). C2s-only,
    /// bodyless. W4-g51 FINAL.
    pub const REQUEST_QUEST_EFFECT: u8 = 144;
    /// `149 DeadCellsDisplayJarTryPlacing` (`MessageID.cs:312`) — the exact
    /// 89 body (`NetMessage.cs:1665-1674`, reader
    /// `MessageBuffer.cs:4450-4466`, host-only
    /// `TEDeadCellsDisplayJar.TryPlacing`). Client send:
    /// `TEDeadCellsDisplayJar.cs:150`. C2s-only. W4-g51 FINAL.
    pub const DEAD_CELLS_JAR_TRY_PLACING: u8 = 149;
    /// `156 TELeashedEntityAnchorPlaceItem` (`MessageID.cs:326`) — writer
    /// `NetMessage.cs:1654-1658` (three shorts: x, y, itemType), reader
    /// `MessageBuffer.cs:4439-4449` (host-only `Point16` lookup +
    /// `InsertItem`). Client sends: `TELeashedEntityAnchorWithItem.cs:60`,
    /// `TEKiteAnchor.cs:66`. C2s-only. W4-g51 FINAL.
    pub const LEASHED_ANCHOR_PLACE_ITEM: u8 = 156;

    // ---- S1-I-1 W4-f21: the net-id TAIL census (MessageID 1-162 vs net.rs +
    // the d89-d100/c27 lanes). Bodies + codecs only; the dispatcher apply/relay
    // arms are the g48-g52 apply-wiring lanes / S1-I-4. ----
    /// `24 UnusedMeleeStrike` (`MessageID.cs:57`) — DEAD: no `SendData(24)`
    /// call site anywhere; the writer arm exists (`NetMessage.cs:771-774`,
    /// `(short)npc + (byte)player`) but the reader asserts false
    /// (`MessageBuffer.cs:1758-1760`, `Invariant.Assert(false,
    /// "UnusedMeleeStrike")`) and reads NOTHING — there is no live reader
    /// codec to port. d91 censused it dead; constant + census doc only, the
    /// writer bytes recorded above verbatim (no variant is invented for an
    /// asserting reader).
    pub const UNUSED_MELEE_STRIKE: u8 = 24;
    /// `25 Unused25` (`MessageID.cs:59-60`, `[Old("Deprecated. Use
    /// NetTextModule instead.")]`) — no writer arm, no body; the reader's
    /// ignore group (`MessageBuffer.cs:4483-4490`, shared with
    /// 15/26/44/67/83/93) accepts and drops it.
    pub const UNUSED_25: u8 = 25;
    /// `26 Unused26` (`MessageID.cs:62-63`, `[Old("Deprecated.")]`) — no
    /// writer arm, no body; the same reader ignore group
    /// (`MessageBuffer.cs:4483-4490`).
    pub const UNUSED_26: u8 = 26;
    /// `39 ReleaseItemOwnership` (`MessageID.cs:89`) — live: writer
    /// `NetMessage.cs:948-951`, reader
    /// `MessageBuffer.cs:2232-2255`; the client releases its reservation
    /// (`WorldItem.cs:256`), the host re-assigns and may answer with `22`
    /// (`WorldItem.cs:264` sends it to one client).
    pub const RELEASE_ITEM_OWNERSHIP: u8 = 39;
    /// `93 SocialHandshake` (`MessageID.cs:200`) — no writer arm, no body;
    /// the reader ignore group (`MessageBuffer.cs:4483-4490`). Unlike its
    /// group peers it IS accept-gate-whitelisted pre-spawn
    /// (`MessageBuffer.cs:165`'s `b != 93` escape) — the C# accepts the
    /// frame early, then drops it.
    pub const SOCIAL_HANDSHAKE: u8 = 93;

    // ---- W4-c27: the entity-state ids (apply/relay arms land with them) ----
}

// ===========================================================================
// Client state machine (Netplay.Connection.State)
// ===========================================================================

/// The client's connection states — the transitions are the `Netplay.cs:712-797`
/// `InnerClientLoop` plus the message cases that set `Connection.State`.
pub mod client_state {
    /// Not connected yet; the first connected tick sends `1 Connect`
    /// (`Netplay.cs:722-727`).
    pub const NOT_CONNECTED: i32 = 0;
    /// `1 Connect` sent, waiting for the server's answer (`Ping.Reset()`,
    /// `Netplay.cs:725-727`).
    pub const CONNECT_SENT: i32 = 1;
    /// `3 PlayerId` received: the player pushes its data
    /// (`MessageBuffer.cs:233-239`).
    pub const PLAYER_DATA: i32 = 2;
    /// The push ended with `6 WorldRequest` (`MessageBuffer.cs:277-281`).
    pub const WORLD_REQUESTED: i32 = 3;
    /// `7 WorldInfo` received (`MessageBuffer.cs:658`).
    pub const WORLD_INFO: i32 = 4;
    /// The world header is in, the tiles stream next (`Netplay.cs:737-758`'s
    /// `WorldGen.clearWorld` step — the port installs the streamed world).
    pub const WORLD_LOADING: i32 = 5;
    /// `8 SpawnRequest` sent (`Netplay.cs:764-769`).
    pub const SPAWN_REQUESTED: i32 = 6;
    /// `49 InitialSpawn` received: the player spawns in (`SpawningIntoWorld`,
    /// `MessageBuffer.cs:2447-2453`). NOT "world stream complete" — the old
    /// `WORLD_COMPLETE` reading was wrong (research/17 deviation 3, fixed
    /// S1-E-28); the stream completes with the section walk itself.
    pub const IN_WORLD: i32 = 10;
}

/// The server's per-slot states — the C# `Netplay.Clients[i].State` setters.
/// (Distinct from [`client_state`]: the two sides keep their own counters.)
pub mod slot_state {
    /// Fresh slot: only `1 Connect` is accepted
    /// (`MessageBuffer.cs:199-202`'s guard and the `State == 0` gate).
    pub const FRESH: i32 = 0;
    /// Version matched, the server has a password: only `38 Password`
    /// (`MessageBuffer.cs:210-214`).
    pub const AWAITING_PASSWORD: i32 = -1;
    /// Connected (no password, or the right one); `3 PlayerId` was sent
    /// (`MessageBuffer.cs:207`/`:2223`).
    pub const CONNECTED: i32 = 1;
    /// The client answered with `6 WorldRequest` (`MessageBuffer.cs:467`).
    pub const WORLD_REQUESTED: i32 = 2;
    /// The client sent `8 SpawnRequest` (`MessageBuffer.cs:808`).
    pub const SPAWN_REQUESTED: i32 = 3;
    /// Fully in-world: the client sent `12 PlayerSpawn`
    /// (`MessageBuffer.cs:925-929`).
    pub const IN_WORLD: i32 = 10;
}

// ===========================================================================
// Wire primitives
// ===========================================================================

/// Packet invariants: `len < 3` is a protocol error (`CheckBytes`,
/// `NetMessage.cs:2619`; its `Invalid packet` throw at `:2666`) and
/// `len > ushort::MAX` cannot be framed at all (`SendData`'s backfill,
/// `NetMessage.cs:1782-1789`, whose `Maximum packet length exceeded` throw is
/// at `:1785`).
pub const MIN_PACKET: usize = 3;
pub const MAX_PACKET: usize = u16::MAX as usize;

/// `bitsByte` (`Terraria/Utils.cs`'s `BitsByte`): eight bools in one byte,
/// written as a single byte between the two float halves of a `Vector2` in
/// some bodies. `set(i, v)` mirrors C#'s indexer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BitsByte(pub u8);

impl BitsByte {
    pub fn new() -> Self {
        Self(0)
    }
    pub fn set(&mut self, i: usize, v: bool) {
        if i < 8 {
            if v {
                self.0 |= 1 << i;
            } else {
                self.0 &= !(1 << i);
            }
        }
    }
    pub fn get(&self, i: usize) -> bool {
        i < 8 && self.0 & (1 << i) != 0
    }
}

/// `Utils.ReadRGB`'s three bytes (`Utils.cs:1369-1374`): R, G, B in order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

/// A `NetworkText` (`Localization/NetworkText.cs:6-90`): mode byte
/// (0 Literal / 1 Formattable / 2 LocalizationKey) + text, and for modes 1/2
/// the substitution count byte and each substitution recursively
/// (`NetworkText.cs:65-82`). The raw mode/key/template/substitutions are
/// KEPT (wrapped as [`crate::chat::WireText`], the shared NetworkText model)
/// so a keyed server text (`Lang.mp[i]`, `CLI.ServerIsFull`,
/// `LegacyInterface.44`) is written as mode 2 and `IsFromKey` is
/// reproducible (`NetworkText.cs:123-130`). Resolution happens on demand via
/// [`Self::resolve`] / [`Self::resolve_with`] (C# `ToString()`,
/// `NetworkText.cs:132-177`), including the `Crossplay.UPNPMessage`
/// `Main.HidePassword` masking (`NetworkText.cs:146-165`); the UI never sees
/// a raw localization key (AUDIT a14-n02-1, c6949, c6950).
#[derive(Clone, Debug, PartialEq)]
pub struct NetText(pub crate::chat::WireText);

impl NetText {
    /// `NetworkText.FromLiteral` (`NetworkText.cs:52-55`): mode 0.
    pub fn literal(s: impl Into<String>) -> Self {
        Self(crate::chat::WireText::literal(s))
    }
    /// `NetworkText.FromKey` (`NetworkText.cs:57-63`): mode 2.
    pub fn from_key(key: &str, subs: Vec<crate::chat::WireText>) -> Self {
        Self(crate::chat::WireText::key(key, subs))
    }
    /// `NetworkText.FromFormattable` (`NetworkText.cs:44-50`): mode 1.
    pub fn from_formattable(template: &str, subs: Vec<crate::chat::WireText>) -> Self {
        Self(crate::chat::WireText::formattable(template, subs))
    }
    /// `NetworkText.IsFromKey` (`NetworkText.cs:123-130`).
    pub fn is_from_key(&self, key: &str) -> bool {
        matches!(&self.0, crate::chat::WireText::Key { key: k, .. } if k == key)
    }
    /// `NetworkText.ToString()` (`NetworkText.cs:132-177`) with the local
    /// `Main.HidePassword` setting (`Settings::hide_password`): a
    /// `Crossplay.UPNPMessage` LocalizationKey masks each LITERAL
    /// substitution with one `*` per UTF-16 code unit before
    /// `Language.GetTextValue` (`NetworkText.cs:146-165`, c6950).
    pub fn resolve_with(&self, hide_password: bool) -> String {
        match &self.0 {
            crate::chat::WireText::Key { key, subs }
                if hide_password && key == "Crossplay.UPNPMessage" =>
            {
                let masked: Vec<String> = subs
                    .iter()
                    .map(|s| match s {
                        crate::chat::WireText::Literal(t) => {
                            "*".repeat(t.encode_utf16().count())
                        }
                        other => other.resolve(),
                    })
                    .collect();
                crate::lang::text_args(key, &masked)
            }
            other => other.resolve(),
        }
    }
    /// `NetworkText.ToString()` (`NetworkText.cs:132-177`) with
    /// `HidePassword` off.
    pub fn resolve(&self) -> String {
        self.0.resolve()
    }
    /// Maps a decoded `2 Disconnect` NetworkText onto [`DisconnectReason`]:
    /// a `LocalizationKey` keeps its key (so `IsFromKey` still answers,
    /// c6949), its substitutions resolved to literal strings; everything else
    /// becomes the resolved literal.
    pub fn into_disconnect_reason(self) -> DisconnectReason {
        match self.0 {
            crate::chat::WireText::Key { key, subs } => DisconnectReason::Key {
                key,
                subs: subs.iter().map(|s| s.resolve()).collect(),
            },
            other => DisconnectReason::Literal(other.resolve()),
        }
    }

    /// `NetworkText.Serialize` (`NetworkText.cs:65-82`): the mode byte, the
    /// text, and — for modes 1/2 — the substitution count byte plus each
    /// substitution recursively.
    pub fn write_to(self, w: NetWriter) -> NetWriter {
        self.0.write_to(w)
    }
    /// `NetworkText.Deserialize` (`NetworkText.cs:84-90` + `:104-114`):
    /// mode, string, then — for every non-literal mode — a substitution
    /// count byte and that many recursively serialized substitutions. The
    /// raw mode/key/substitutions are kept (the caller resolves when it
    /// displays the text), so the following field stays aligned and the key
    /// survives (`9 Status`, `107 SmartText`, `2 Disconnect`).
    pub fn read_from(r: &mut NetReader) -> Option<Self> {
        let mode = r.u8()?;
        let s = r.str()?;
        let mut subs: Vec<crate::chat::WireText> = Vec::new();
        if mode != 0 {
            let count = r.u8()?;
            for _ in 0..count {
                subs.push(Self::read_from(r)?.0);
            }
        }
        let text = match mode {
            // `Mode.LocalizationKey` (`NetworkText.cs:57-63`).
            2 => crate::chat::WireText::Key { key: s, subs },
            // `Mode.Formattable` (`NetworkText.cs:44-50`).
            1 => crate::chat::WireText::Formattable { template: s, subs },
            // `Mode.Literal` and anything unknown: the text as sent.
            _ => crate::chat::WireText::Literal(s),
        };
        Some(Self(text))
    }
}

impl From<String> for NetText {
    fn from(s: String) -> Self {
        Self::literal(s)
    }
}

impl From<&str> for NetText {
    fn from(s: &str) -> Self {
        Self::literal(s)
    }
}

impl Default for NetText {
    fn default() -> Self {
        Self::literal(String::new())
    }
}

/// `Mode.Formattable` → `string.Format(_text, _substitutions)`
/// (`Localization/NetworkText.cs:140-145`): the shared `string.Format` clone,
/// but the substitutions are `NetworkText[]` (`:17`, `:29-42`) and class
/// `NetworkText` implements no `IFormattable`, so the `:spec` is ignored and
/// `ToString()` is used (alignment still pads). A format error (out-of-range
/// index, malformed placeholder) falls back to the empty literal, mirroring
/// `string.Format`'s `FormatException` catch and `SetToEmptyLiteral()`
/// (`NetworkText.cs:171-176`, AUDIT 4 c7103-c7108/c7111/c7112).
#[allow(dead_code)]
fn format_mode_text(template: &str, subs: &[String]) -> String {
    tr_core::localization::format_net_strict(template, subs).unwrap_or_default()
}

/// `132 PlayLegacySound`'s `NetSoundInfo` (`NetMessage.cs:23-54`): the
/// position, the `SoundID.SoundByIndex` key, and the three optional
/// overrides (`-1`/`-1f` on the writer = absent, so the local style/volume/
/// pitch applies). L7-9.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayLegacySound {
    pub x: f32,
    pub y: f32,
    pub sound_index: u16,
    pub style: Option<i32>,
    pub volume: Option<f32>,
    pub pitch: Option<f32>,
}

impl PlayLegacySound {
    /// `NetSoundInfo.WriteSelfTo` (`NetMessage.cs:35-53`).
    pub fn write_to(&self, w: NetWriter) -> NetWriter {
        let mut b = BitsByte::new();
        b.set(0, self.style.is_some());
        b.set(1, self.volume.is_some());
        b.set(2, self.pitch.is_some());
        let mut w = w.f32(self.x).f32(self.y).u16(self.sound_index).bitsbyte(b);
        if let Some(v) = self.style {
            w = w.i32(v);
        }
        if let Some(v) = self.volume {
            w = w.f32(v);
        }
        if let Some(v) = self.pitch {
            w = w.f32(v);
        }
        w
    }
    /// `MessageBuffer.cs:4240-4252`'s reader.
    pub fn read_from(r: &mut NetReader) -> Option<Self> {
        let x = r.f32()?;
        let y = r.f32()?;
        let sound_index = r.u16()?;
        let b = r.bitsbyte()?.0;
        let style = if b & 0x01 != 0 { Some(r.i32()?) } else { None };
        let volume = if b & 0x02 != 0 { Some(r.f32()?) } else { None };
        let pitch = if b & 0x04 != 0 { Some(r.f32()?) } else { None };
        Some(Self {
            x,
            y,
            sound_index,
            style,
            volume,
            pitch,
        })
    }
}

/// `BinaryWriter`'s little-endian primitives, framed like the C# per-message
/// writers (`NetMessage.cs:128-131` reserves two length bytes, writes the id,
/// then the body; the backfill at `:1782-1789` closes it).
pub struct NetWriter {
    buf: Vec<u8>,
}

impl NetWriter {
    /// Opens a frame: two reserved length bytes then the message id, exactly
    /// like `SendData`'s `Position += 2; writer.Write((byte)msgType)`.
    pub fn open(msg_id: u8) -> Self {
        // AUDIT a14-n01-3: `GetData` drops any id >= `MessageID.Count`
        // (`MessageBuffer.cs:140-143`, `MessageID.cs:346`), so a frame id
        // outside `0..166` is unreadable by the reference peer. `0` is the
        // body-only `NetModule` helper's placeholder.
        debug_assert!(
            msg_id < id::MESSAGE_ID_COUNT,
            "wire id {msg_id} >= MessageID.Count (166) — GetData drops it"
        );
        let mut buf = Vec::with_capacity(64);
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf.push(msg_id);
        Self { buf }
    }

    pub fn u8(mut self, v: u8) -> Self {
        self.buf.push(v);
        self
    }
    pub fn i8(mut self, v: i8) -> Self {
        self.buf.push(v as u8);
        self
    }
    pub fn u16(mut self, v: u16) -> Self {
        self.buf.extend_from_slice(&v.to_le_bytes());
        self
    }
    pub fn i16(mut self, v: i16) -> Self {
        self.buf.extend_from_slice(&v.to_le_bytes());
        self
    }
    pub fn u32(mut self, v: u32) -> Self {
        self.buf.extend_from_slice(&v.to_le_bytes());
        self
    }
    pub fn i32(mut self, v: i32) -> Self {
        self.buf.extend_from_slice(&v.to_le_bytes());
        self
    }
    pub fn u64(mut self, v: u64) -> Self {
        self.buf.extend_from_slice(&v.to_le_bytes());
        self
    }
    pub fn f32(mut self, v: f32) -> Self {
        self.buf.extend_from_slice(&v.to_bits().to_le_bytes());
        self
    }
    pub fn f64(mut self, v: f64) -> Self {
        self.buf.extend_from_slice(&v.to_bits().to_le_bytes());
        self
    }
    pub fn bool(mut self, v: bool) -> Self {
        self.buf.push(v as u8);
        self
    }
    pub fn bitsbyte(mut self, v: BitsByte) -> Self {
        self.buf.push(v.0);
        self
    }
    pub fn rgb(mut self, v: Rgb) -> Self {
        self.buf.push(v.0);
        self.buf.push(v.1);
        self.buf.push(v.2);
        self
    }
    /// `BinaryWriter.Write(string)` = the 7-bit-encoded length + the UTF-8
    /// bytes (`BinaryWriter.cs`'s `Write7BitEncodedInt`).
    pub fn str(mut self, s: &str) -> Self {
        let b = s.as_bytes();
        write_u7(&mut self.buf, b.len() as u32);
        self.buf.extend_from_slice(b);
        self
    }
    /// Length-prefixed raw bytes for the internal chunk/snapshot bodies.
    pub fn bytes(mut self, b: &[u8]) -> Self {
        self.buf.extend_from_slice(&(b.len() as u32).to_le_bytes());
        self.buf.extend_from_slice(b);
        self
    }
    /// Appends raw bytes with no length prefix (the deflate blob's tail of
    /// a `10 TileBlock` frame).
    pub fn raw(mut self, b: &[u8]) -> Self {
        self.buf.extend_from_slice(b);
        self
    }
    /// The 7-bit-encoded int on its own (`BinaryWriter`'s
    /// `Write7BitEncodedInt` without a following payload).
    pub fn u7(mut self, v: u32) -> Self {
        write_u7(&mut self.buf, v);
        self
    }

    /// Closes the frame: backfills the length (`NetMessage.cs:1782-1789`).
    /// The length covers the whole packet, header included.
    ///
    /// AUDIT a14-n02-4: an oversize body is a **logged drop**, never a panic.
    /// The C# `SendData` throws `Maximum packet length exceeded`
    /// (`NetMessage.cs:1783-1785`) inside `TrySendData`, which catches it and
    /// returns false (`:70-81`). A `[u16]` length cannot represent
    /// `len > u16::MAX`, so the frame keeps its `0` placeholder header and is
    /// dropped by [`write_frame`] before it reaches the socket — the
    /// `TrySendData` false analogue, without changing every
    /// `Vec<u8>`-returning `encode` caller.
    pub fn finish(mut self) -> Vec<u8> {
        let len = self.buf.len();
        if len > MAX_PACKET {
            log::error!(
                "net: packet over {MAX_PACKET} bytes ({len}); dropped \
                 (Maximum packet length exceeded)"
            );
            // `TrySendData`'s catch returns false and the frame never
            // reaches the socket (`NetMessage.cs:70-81`). An empty frame is
            // the port's drop: the writer skips it instead of writing a
            // wrapped `(ushort)len` header (a14-n02-4).
            return Vec::new();
        }
        self.buf[0..2].copy_from_slice(&(len as u16).to_le_bytes());
        self.buf
    }
}

/// `BinaryReader`'s primitives; a truncated body returns `None`, which the
/// decoders turn into a dropped frame (the C# throws `EndOfStreamException`).
pub struct NetReader<'a> {
    d: &'a [u8],
    p: usize,
}

impl<'a> NetReader<'a> {
    pub fn new(d: &'a [u8]) -> Self {
        Self { d, p: 0 }
    }
    /// Bytes still unread.
    pub fn remaining(&self) -> usize {
        self.d.len().saturating_sub(self.p)
    }
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.p.checked_add(n)?;
        let s = self.d.get(self.p..end)?;
        self.p = end;
        Some(s)
    }
    pub fn u8(&mut self) -> Option<u8> {
        self.take(1).map(|s| s[0])
    }
    pub fn i8(&mut self) -> Option<i8> {
        self.u8().map(|v| v as i8)
    }
    pub fn u16(&mut self) -> Option<u16> {
        self.take(2).map(|s| u16::from_le_bytes([s[0], s[1]]))
    }
    pub fn i16(&mut self) -> Option<i16> {
        self.u16().map(|v| v as i16)
    }
    pub fn u32(&mut self) -> Option<u32> {
        self.take(4)
            .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }
    pub fn i32(&mut self) -> Option<i32> {
        self.u32().map(|v| v as i32)
    }
    pub fn u64(&mut self) -> Option<u64> {
        self.take(8)
            .map(|s| u64::from_le_bytes(s.try_into().expect("take(8)")))
    }
    pub fn f32(&mut self) -> Option<f32> {
        self.u32().map(f32::from_bits)
    }
    pub fn f64(&mut self) -> Option<f64> {
        self.u64().map(f64::from_bits)
    }
    pub fn bool(&mut self) -> Option<bool> {
        self.u8().map(|v| v != 0)
    }
    pub fn bitsbyte(&mut self) -> Option<BitsByte> {
        self.u8().map(BitsByte)
    }
    pub fn rgb(&mut self) -> Option<Rgb> {
        let r = self.u8()?;
        let g = self.u8()?;
        let b = self.u8()?;
        Some(Rgb(r, g, b))
    }
    pub fn str(&mut self) -> Option<String> {
        let n = self.read_u7()? as usize;
        let b = self.take(n)?;
        Some(String::from_utf8_lossy(b).into_owned())
    }
    /// Length-prefixed raw bytes (the internal chunk bodies).
    pub fn bytes(&mut self) -> Option<Vec<u8>> {
        let n = self.u32()? as usize;
        self.take(n).map(|s| s.to_vec())
    }
    /// A standalone 7-bit-encoded int.
    pub fn u7(&mut self) -> Option<u32> {
        self.read_u7()
    }
    /// The unread remainder (the deflate blob of a `10` body).
    pub fn rest(&mut self) -> Option<&'a [u8]> {
        self.take(self.remaining())
    }
    /// `Utils.Read7BitEncodedInt` (`Utils.cs:1453-1472`): four 7-bit groups,
    /// then a fifth byte that must be `<= 15` (`if (b > 15) throw
    /// FormatException("Bad 7bit encoded int")`) — otherwise the int is
    /// malformed (`None`). AUDIT 18/a18-203.
    fn read_u7(&mut self) -> Option<u32> {
        let mut v: u32 = 0;
        for shift in 0..4 {
            let b = self.u8()?;
            v |= ((b & 0x7F) as u32) << (shift * 7);
            if b & 0x80 == 0 {
                return Some(v);
            }
        }
        let b = self.u8()?;
        if b > 15 {
            return None;
        }
        Some(v | ((b as u32) << 28))
    }
}

fn write_u7(buf: &mut Vec<u8>, mut v: u32) {
    while v >= 0x80 {
        buf.push((v as u8) | 0x80);
        v >>= 7;
    }
    buf.push(v as u8);
}

/// `BinaryWriter.Write(string)` — a 7-bit byte length then UTF-8 (`NetReader::str`).
fn write_cs_string(buf: &mut Vec<u8>, s: &str) {
    write_u7(buf, s.len() as u32);
    buf.extend_from_slice(s.as_bytes());
}

/// Writes one frame. The frame from `NetWriter::finish` already carries its
/// own `[u16 length][id][body]` header (`SendPacket` sends the shared buffer
/// whose first two bytes are the length, `NetMessage.cs:1854-1858`), so the
/// length is written exactly once.
///
/// AUDIT a14-n02-4: an over-cap frame is dropped (logged) instead of panicking
/// — the port's `TrySendData` returning false after catching `SendData`'s
/// `Maximum packet length exceeded` throw (`NetMessage.cs:1783-1785`,
/// `:70-81`). Nothing is written, so the peer's length-delimited stream stays
/// in sync.
fn write_frame(w: &mut impl Write, frame: &[u8]) -> std::io::Result<()> {
    // `NetWriter::finish` returns an empty frame for an over-cap packet
    // (the `TrySendData` false analogue, a14-n02-4): drop it here instead of
    // tripping the length assert or writing a wrapped header.
    if frame.is_empty() {
        return Ok(());
    }
    if frame.len() > MAX_PACKET {
        log::error!(
            "net: dropping a {}-byte frame over the {MAX_PACKET} cap",
            frame.len()
        );
        return Ok(());
    }
    debug_assert!(frame.len() >= MIN_PACKET);
    w.write_all(frame)
}

/// Reads one framed packet and strips the length header, so the returned
/// payload starts at the id byte. A `len < 3` header is what the C#
/// `CheckBytes` throws `Invalid packet. Message size too small` for
/// (`NetMessage.cs:2664-2667`): its catch logs via `LogMessageError`
/// (`:2688-2693`) and resets the receive buffer (`num2 = 0; num = 0;` →
/// `totalData = 0`, `:2694-2701`) while the connection stays open. This
/// returns an `InvalidData` error for the bad header and the reader loops
/// log it and keep reading (AUDIT 18/a18-268, c7072).
fn read_frame(r: &mut impl Read) -> std::io::Result<Vec<u8>> {
    let mut len = [0u8; 2];
    r.read_exact(&mut len)?;
    let len = u16::from_le_bytes(len) as usize;
    if len < MIN_PACKET {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "invalid packet. Message size too small",
        ));
    }
    // The length covers the whole packet (the two length bytes included), so
    // only `len - 2` more bytes follow on the wire.
    let mut buf = vec![0u8; len - 2];
    r.read_exact(&mut buf)?;
    Ok(buf)
}

// ===========================================================================
// Sections (200x150 tiles — `Netplay.GetSectionX/Y`, Netplay.cs:1085-1093)
// ===========================================================================

/// A tile section's width and height (`Main.maxSectionsX/Y`,
/// `Main.cs:1102-1104`).
pub const SECTION_W: i32 = 200;
pub const SECTION_H: i32 = 150;

/// The tile → section mapping (`Netplay.GetSectionX`, `Netplay.cs:1085-1088`:
/// C# integer division truncates toward zero — NOT `div_euclid`; L7-11).
pub fn section_x(tile_x: i32) -> i32 {
    tile_x / SECTION_W
}

/// `Netplay.GetSectionY` (`Netplay.cs:1090-1093`).
pub fn section_y(tile_y: i32) -> i32 {
    tile_y / SECTION_H
}

/// The section grid dimensions for a world (`Main.maxSectionsX = maxTilesX /
/// 200`, `Main.cs:1102-1104`: floor, no round-up; L7-11). Vanilla world
/// sizes divide exactly, so this is also the covering count for them.
pub fn sections_x(world_w: i32) -> i32 {
    world_w / SECTION_W
}

pub fn sections_y(world_h: i32) -> i32 {
    world_h / SECTION_H
}

/// The port's streaming grid: the same section count but with the partial
/// trailing strip included, so a miniature/test world whose size is not a
/// 200 (or 150) multiple still streams every tile. For every vanilla world
/// size this equals [`sections_x`]/[`sections_y`].
///
/// R-L7-9: production streaming uses the floor [`stream_sections_x`] grid now
/// (the C# `Main.maxSections`); this ceil form is kept for the section
/// census test and any full-coverage caller.
#[allow(dead_code)]
pub fn covered_sections_x(world_w: i32) -> i32 {
    (world_w.max(0) + SECTION_W - 1) / SECTION_W
}

#[allow(dead_code)]
pub fn covered_sections_y(world_h: i32) -> i32 {
    (world_h.max(0) + SECTION_H - 1) / SECTION_H
}

/// The streaming grid: the C# `Main.maxSectionsX/Y` count (floor, `Main.cs:
/// 1102-1104`) with a one-section floor so a sub-section test world still
/// streams. R-L7-9: the port's streaming used the ceil [`covered_sections_x`]
/// grid, which sends one extra trailing row/column for a non-vanilla world
/// size and can push a C# client past `Main.tile`; the faithful stream walks
/// the floor grid (vanilla sizes divide exactly, so this is identical there).
pub fn stream_sections_x(world_w: i32) -> i32 {
    sections_x(world_w).max(1)
}

pub fn stream_sections_y(world_h: i32) -> i32 {
    sections_y(world_h).max(1)
}

// ===========================================================================
// Payload structs
// ===========================================================================

/// The render-facing remote-player snapshot. The wire fields arrive via
/// `13 PlayerState`; `off_x/off_y` are the client-side smoothing accumulator
/// (`Player.netOffset`'s port, `MessageBuffer.cs:1004-1008`) and never cross
/// the wire.
#[derive(Clone, Debug)]
pub struct PlayerNet {
    pub id: u32,
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub hp: i32,
    pub max_hp: i32,
    /// `Main.player[id].statDefense` (`Player.cs:18428`): no network packet
    /// carries it (`MessageBuffer.cs` never writes `statDefense`), so on the
    /// host a remote slot stays at the default 0 — the value
    /// `Main.AnyPlayerReadyToFightKingSlime` (`Main.cs:67011`) reads.
    pub stat_defense: i32,
    /// `Main.player[id].statLifeMax2` — the EFFECTIVE max life (base
    /// `statLifeMax` + buff/equip headroom, `Player.cs:18489`/`:10275`),
    /// carried on the port's `13 PlayerState` extension from the owning
    /// client so a remote heal clamps like `MessageBuffer.cs:3126-3129`
    /// (c2744-c2746). Default 100 = `Player.cs:1910`'s field initializer.
    pub stat_life_max2: i32,
    pub facing: i32,
    pub selected: u16,
    pub on_ground: bool,
    pub leg_frame: u32,
    pub body_frame: u32,
    /// `Player.netOffset` — the visual lag toward zero; drawn at
    /// `x + off_x` (see `netglue::net_offset_decay_tick`).
    pub off_x: f32,
    pub off_y: f32,
    /// `Main.player[id].inventory` - the peer's slot state, fed by the
    /// `5 PlayerInventory` messages (`MessageBuffer.cs:399-462`). The key
    /// is the vanilla `PlayerItemSlotID.SlotId` (i16 — the bank4 rows ride
    /// 699+, W4-g50's 85 restore re-sends them; W4-c28: a u8 key truncated
    /// bank4/loadout ids).
    pub inventory: HashMap<i16, NetItem>,
    /// `Main.player[id].buffType[]`'s live ids, fed by `50 PlayerBuffs`
    /// (`MessageBuffer.cs:2529-2556` sets every listed buff's time to 60).
    pub buffs: Vec<u16>,
    /// `Main.player[id].buffTime[]` for the peer: `50 PlayerBuffs` forces every
    /// listed buff to 60 and clears the tail (`MessageBuffer.cs:2545-2550`).
    /// `Player.UpdateBuffs` decrements only `whoAmI == Main.myPlayer`
    /// (`Player.cs:9946-9949`), so a peer's stored times stay 60 until the next
    /// `50` (never ticked down here) — the `buffTime > 0` gate then keeps the
    /// buff live as C# does.
    pub buff_time: Vec<i32>,
    /// `Main.player[id].flameRingScale`/`.flameRingRot` (`Player.cs:934-936`,
    /// defaults 1.0/0.0) — the per-slot Inferno Potion ring counters
    /// `Main.DrawInfernoRings` advances (`Main.cs:66051-66074`). The peer is
    /// not simulated, so the draw pass owns this state; `inferno` re-derives
    /// from `buffs` containing `116` (`Player.cs:10287-10289`).
    pub flame_ring_scale: f32,
    pub flame_ring_rot: f32,
    /// `Main.player[id].chest` (`Player.cs` field): which container the peer
    /// has open, fed by `80 SyncPlayerChestIndex`
    /// (`MessageBuffer.cs:3216-3227`). `None` = closed (`-1`), the `Default`.
    pub chest: Option<i16>,
    /// W4-g10 FINAL — `petting.isPetting`/`isPetSmall`
    /// (`NetMessage.cs:481-482`, bitsByte23[4]/[5]; the receive side
    /// `MessageBuffer.cs:1043-1044`). The remote draw reads them for the
    /// pat-arm pose; the port's peer render keeps the flag pair only.
    pub petting: bool,
    pub pet_small: bool,
    /// `13 PlayerState` control/state bits mirrored from the peer's own frame
    /// (`MessageBuffer.cs:1016-1042` stores them on `Main.player[n]`):
    /// bitsByte26 (`controlUp..controlDash`, `direction == 1`), bitsByte27
    /// (`pulley/pulleyDir2/velocity/vortexStealth/gravDir/shieldRaised/ghost`),
    /// bitsByte28 (`hovering/voidVault/sitting/downedDD2/petting/petSmall`)
    /// and bitsByte29 (`sleeping/autoReuse/controlDownHold/operatingEntity/
    /// controlUseTile/lastUseSuccess/snapStone`). Re-emitted by the host's
    /// `13` relay and join burst (`NetMessage.cs:456-495`).
    pub control_flags_a: BitsByte,
    pub control_flags_b: BitsByte,
    pub control_flags_c: BitsByte,
    pub control_flags_d: BitsByte,
    /// `Player.netCameraTarget` — the object-tracking camera pan target carried
    /// on `13 PlayerState` bitsByte29[5] + the gated Vector2
    /// (`NetMessage.cs:492`, `:511-514`; `MessageBuffer.cs:1103`). `None` =
    /// `HasValue == false`; `ReportedCameraPosition` (`Player.cs:3899-3909`)
    /// returns this when present, else `position`.
    pub camera_target: Option<(f32, f32)>,
    /// `Player.gravDir` — decoded from bitsByte27 bit 4
    /// (`MessageBuffer.cs:1039`: +1 when set, -1 when clear); 1.0 = normal
    /// gravity (the `Player` ctor default).
    pub grav_dir: f32,
    /// `Player.mount.Type` — the `13 PlayerState` conditional mount body
    /// (`NetMessage.cs:502-505`, decoded at `MessageBuffer.cs:1073-1080`:
    /// `SetMount(type)` while flags_b bit 7 / `Dismount()`), 0 = dismounted.
    /// The peer is not simulated, so [`Self::hitbox`] derives the live
    /// `getRect()` size from it (`Player.cs:29450-29465` `ResizeHitbox`).
    pub mount_type: u16,
    /// `Player.hostile` (`Player.cs:2554`) — fed by `30 TogglePVP`
    /// (`MessageBuffer.cs:1859`, W4-g48); the `117` hurt gate's mutual-PvP
    /// term reads it (`MessageBuffer.cs:3972`; W4-g50).
    pub hostile: bool,
    /// `Player.team` (`Player.cs`) — fed by `12 PlayerSpawn`
    /// (`MessageBuffer.cs:914`) and `45 TeamChange` (`MessageBuffer.cs:2336`,
    /// W4-g49); the PVP chat line's colour keys on it (`:1864`,
    /// `Main.teamColor`), the `102` fan's team gate reads it
    /// (`MessageBuffer.cs:3666`; W4-g50). `i32` = the C# field's type (the
    /// W4-g48 `u8` widened at the g49 union; the wire byte is `u8`).
    pub team: i32,
    /// `Player.SpawnX/SpawnY` — fed by `12` (`MessageBuffer.cs:909-910`).
    pub spawn_x: i16,
    pub spawn_y: i16,
    /// `Player.respawnTimer` / the death counters (`MessageBuffer.cs:911-913`).
    pub respawn_timer: i32,
    pub deaths_pve: i16,
    pub deaths_pvp: i16,
    /// `Player.dead` — the `12` reader latches it when `respawnTimer > 0`
    /// (`MessageBuffer.cs:915-918`); the `16` reader derives it from
    /// `statLife <= 0` (`:1111`).
    pub dead: bool,
    /// `Player.showLastDeath` / `Player.lastDeathPostion` /
    /// `Player.lastDeathTime` (`Player.cs:832-836`): stamped by
    /// `Player.KillMe` (`Player.cs:39225-39227`) for every slot, so the
    /// map draws the peer's death marker (`Main.cs:57263-57287`,
    /// c1695/c1696/c1698/c1703). `None` = never died.
    pub show_last_death: bool,
    pub last_death_position: Option<(f32, f32)>,
    pub last_death_time: Option<std::time::SystemTime>,
    /// `Player.difficulty` (0 softcore / 1 mediumcore / 2 hardcore /
    /// 3 creative) — fed by `4 PlayerInfo`'s bitsByte24 bits 0/1/3
    /// (`NetMessage.cs:168-182`, the same decode the host's accept gate
    /// runs). 0 until the info lands. The tombstone gate
    /// (`NPC.cs:79111-79119`) reads it for every active peer.
    pub difficulty: i32,
    /// `Player.skinVariant`..`shoeColor` — the `4 PlayerInfo` appearance block
    /// (`MessageBuffer.cs:322-347`), stored on the peer snapshot so a remote
    /// body keeps the sender's look (c2950).
    pub skin_variant: u8,
    pub voice_variant: u8,
    pub voice_pitch_offset: f32,
    pub hair: u8,
    pub hair_dye: u8,
    pub hide_visible_accessory: u16,
    pub hide_misc: u8,
    pub hair_color: Rgb,
    pub skin_color: Rgb,
    pub eye_color: Rgb,
    pub shirt_color: Rgb,
    pub under_shirt_color: Rgb,
    pub pants_color: Rgb,
    pub shoe_color: Rgb,
    /// `Player.extraAccessory` — `4 PlayerInfo` bitsByte24 bit 2
    /// (`MessageBuffer.cs:366`).
    pub extra_accessory: bool,
    /// `Player.unlockedSuperCart`/`.enabledSuperCart` — bitsByte25 bits 3/4
    /// (`MessageBuffer.cs:370-371`).
    pub unlocked_super_cart: bool,
    pub enabled_super_cart: bool,
    /// `Player.usedAegisFruit` — bitsByte26 bit 1 (`MessageBuffer.cs:373`).
    pub used_aegis_fruit: bool,
    /// `Player.talkNPC` — fed by `40 SyncTalkNPC`
    /// (`MessageBuffer.cs:2264`); `-1` = not talking, the C# field default.
    /// `None` is the port's `-1` (the `Default`).
    pub talk_npc: Option<i16>,
    /// `Main.player[id].statMana`/`statManaMax`, fed by `42 Unknown42`
    /// (`MessageBuffer.cs:2290-2306`). W4-g49.
    pub mana: i32,
    pub max_mana: i32,
    /// `Main.player[id].anglerQuestsFinished`/`golferScoreAccumulated`, fed
    /// by `76 QuestsCountSync` (`MessageBuffer.cs:3174-3175`). W4-g49.
    pub angler_quests_finished: i32,
    pub golfer_score: i32,
    /// `Main.player[id].stealth` (`Player.cs:1546`, default 1f), fed by
    /// `84 PlayerStealth` (`MessageBuffer.cs:3246-3260`; W4-g50).
    pub stealth: f32,
    /// `Main.player[id].emoteTime` (`Player.cs:792`), fed by the `91`
    /// reader's player-anchor arm (`MessageBuffer.cs:3421`; W4-g50).
    pub emote_time: i32,
    /// `Main.player[id].lastPortalColorIndex`, fed by the `96` reader
    /// (`MessageBuffer.cs:3549`; W4-g50).
    pub last_portal_color_index: i16,
    /// `Main.player[id].MinionRestTargetPoint` (`Player.cs:2990`), fed by
    /// `99 MinionRestTargetUpdate` (`MessageBuffer.cs:3577`; W4-g50).
    pub minion_rest_target_point: (f32, f32),
    /// `Main.player[id].MinionAttackTargetNPC` (`Player.cs:2992`, -1 none),
    /// fed by `115 MinionAttackTargetUpdate` (`MessageBuffer.cs:3591`;
    /// W4-g50).
    pub minion_attack_target_npc: i32,
    /// `Main.player[id]`'s luck factors, fed by `134 UpdatePlayerLuckFactors`
    /// (`MessageBuffer.cs:4164-4193`). Stored-not-simulated on the peer (the
    /// port does not run remote player sims); the local player's live state
    /// is `Player.luck_state`. `None` = never synced (the C# field defaults).
    pub luck: Option<UpdatePlayerLuckFactors>,
    /// `Player.luck` derived on the host from the eight factors
    /// (`MessageBuffer.cs:4188`'s `RecalculateLuck` tail). `Player.luck` is
    /// rebuilt from the factors every tick, so the host can derive the peer's
    /// value without simulating it (a14-g27b-4). 0.0 until a `134` arrives.
    pub derived_luck: f32,
    /// `Main.player[id].piggyBankProjTracker` / `.voidLensChest`, fed by
    /// `142 SyncProjectileTrackers` (`MessageBuffer.cs:4282-4297`).
    /// Stored-not-simulated (the port has no piggy-bank/void-lens projectile
    /// tracking consumer yet). `None` = never synced (the C# field defaults).
    pub trackers: Option<ProjectileTrackers>,
    /// `Main.player[id].CurrentLoadoutIndex` / `.hideVisibleAccessory`, fed
    /// by `147 SyncLoadout` (`MessageBuffer.cs:4434-4449`). The two
    /// `EquipmentLoadout.Swap` calls run on the peer's snapshot inventory
    /// rows (`apply_peer_sync_loadout`), and the accessory-visibility bits
    /// unpack into the peer mask. `None` = never synced.
    pub loadout: Option<SyncLoadout>,
    /// `Main.player[id].host`, fed by `161 HostToken`
    /// (`MessageBuffer.cs:4579-4584`), compared against the configured
    /// `Netplay.HostToken` (the port's `TR_HOST_TOKEN`, `crate::env::host_token`).
    pub host: bool,
    /// `Player.spectating` (`Player.cs:1618`, default -1 = not spectating),
    /// fed by `150 SpectatePlayer` (`MessageBuffer.cs:4467-4491`; host
    /// `SetOrRequestSpectating` `Player.cs:17331-17374` / stop relay
    /// `:4483-4484`, client apply `:4486-4489`). Stored-not-simulated (the
    /// spectating camera is unported).
    pub spectating: i16,
    /// `Main.countsAsHostForGameplay[id]`, fed by `139 SetCountsAsHostForGameplay`
    /// (`MessageBuffer.cs:4230-4237`). The flag gates a co-op peer's host-side
    /// gameplay authority (`CreativePowersHelper.cs:217`); the port stores it
    /// on the peer snapshot (the creative-power authority check is unported).
    /// W4-g51 f21 cross-check.
    pub counts_as_host: bool,
    /// `Main.player[id].zone1..5` + `townNPCs`, fed by `36 SyncPlayerZone`
    /// (`MessageBuffer.cs:2262-2267`). W4-c27. The sole representation of the
    /// 36-zone state (the c27 duplicate `zones`/`town_npcs` pair is gone).
    pub zone: PlayerZone,
    /// `Player.itemRotation`/`itemAnimation`, fed by `41
    /// ItemRotationAndAnimation` (`MessageBuffer.cs:2352-2354`); `channel`
    /// re-derived from the selected inventory item (`:2355`). W4-c27.
    pub item_rotation: f32,
    pub item_animation: i16,
    pub channel: bool,
    /// `Player.itemAnimationMax` for the peer (`MessageBuffer.cs:2354`); the
    /// 41 body carries it (a14-g19-1). Defaults 0 = never synced.
    pub item_animation_max: i16,
    /// `Player.reuseDelay` re-derived from the peer's selected item
    /// (`MessageBuffer.cs:2356`, the host relays it) — the port mirrors it
    /// from the synced `5` inventory rows.
    pub reuse_delay: i16,
    /// `Player.immuneAlpha` (`Player.cs:1126`) for the peer, set to 255 by
    /// `135 DeadPlayer` (`MessageBuffer.cs:4301-4309`) and reset when the
    /// peer's hp climbs above 0 (a14-g19-8). `GetImmuneAlpha`-style draw
    /// consumers read it as the ghost fade.
    pub immune_alpha: i32,
    /// `Player.SyncDodge`'s kind for the peer (62 body, `MessageBuffer.cs:
    /// 2969-2984`, `Player.cs:38375-38516`): 1/2 the shadow dodge, 4 the
    /// brain-of-confusion latch. The peer half of `apply_net_dodge` reads it
    /// (a14-g18-5). 0 = no dodge.
    pub dodge_kind: u8,
    /// The peer's dodge immunity window in ticks (`Player.immuneTime`), armed
    /// by the 62 kind (120/80 shadow, 90 brain).
    pub immune_time: i32,
    /// `Player.immune` / `.deadTime` / `.active` / `.immuneNoBlink` — the
    /// `158 ExtraSpawnLoaded` peer half has to stamp the `Player.Spawn`
    /// (`Player.cs:37960-38020`) resets (a18-139 c0311).
    pub immune: bool,
    pub dead_time: i32,
    pub active: bool,
    pub immune_no_blink: bool,
    /// `Player.wet`/`.wetCount`/`.lavaWet` — the `Spawn` block clears the
    /// liquid state (`Player.cs:37983-37987`).
    pub wet: bool,
    pub wet_count: i32,
    pub lava_wet: bool,
    /// `Player.fallStart`/`.fallStart2` — `ResetFallDamage` seeds them from
    /// `position.Y / 16f` (`Player.cs:38065-38068`).
    pub fall_start: i32,
    pub fall_start2: i32,
    /// `Player.brainOfConfusionDodgeAnimationCounter` for the peer
    /// (`Player.cs:38401`, set 300 by a kind-4 `BrainOfConfusionDodge` and
    /// decremented per tick like `Player.cs:18895-18898`). Drives the remote
    /// copy's dodge afterimage draw; 0 = inactive.
    pub brain_of_confusion_dodge_animation_counter: i32,
    /// `Player.teleportTime` / `Player.teleportStyle` for the peer's `96`
    /// portal teleport: `Player.Teleport` latches `teleportTime = 1f`,
    /// `teleportStyle = Style` at its tail (`Player.cs:37837-37838`) for ANY
    /// slot; the Entry/Exit dust multiplier is
    /// `MathHelper.Clamp(1f - teleportTime * 0.99f, 0.01f, 1f)` (`:37789`).
    /// The peer is not simulated, so the `UpdateTeleportVisuals` decay
    /// (`:16715-16772`) is applied lazily by [`Self::teleport_time_at`] from
    /// the `App::game_update_count` tick delta (`teleport_tick`).
    pub teleport_time: f32,
    pub teleport_style_id: i32,
    /// `App::game_update_count` when `teleport_time` was latched (the lazy
    /// decay anchor).
    pub teleport_tick: u32,
    /// `Player.unlockedBiomeTorches` — fed by `4 PlayerInfo`'s bitsByte21
    /// bit 2 (`NetMessage.cs:186` / `MessageBuffer.cs:370`, W4-f33). The
    /// peer's own conversion gates read it locally in the C#; the port
    /// carries it for parity with the wire (the 5043 use's `SendData(4)`
    /// re-announces it, `Player.cs:45240`).
    pub unlocked_biome_torches: bool,
    /// `Player.UsingBiomeTorches` — bitsByte21 bit 0 (`NetMessage.cs:184` /
    /// `MessageBuffer.cs:368`, W4-f33): the builder-toggle half of the pair.
    pub using_biome_torches: bool,
    /// `Player.happyFunTorchTime` — bitsByte21 bit 1 (`NetMessage.cs:185` /
    /// `MessageBuffer.cs:369`, W4-f33): the Torch God event runs on the peer.
    pub happy_fun_torch_time: bool,
    /// `Player.ateArtisanBread` — fed by `4 PlayerInfo`'s bitsByte22 bit 6
    /// (`MessageBuffer.cs:380`, W4-g90). The peer's own shop gate reads it
    /// locally in the C# (`Chest.cs:2958` reads `Main.myPlayer`); the port
    /// carries it for parity with the wire.
    pub ate_artisan_bread: bool,
    /// `Player.usedAegisCrystal` — fed by `4 PlayerInfo`'s bitsByte22 bit 0
    /// (`MessageBuffer.cs:374`, W4-g90 lane 7).
    pub used_aegis_crystal: bool,
    /// `Player.usedArcaneCrystal` — bitsByte22 bit 2 (`MessageBuffer.cs:376`).
    pub used_arcane_crystal: bool,
    /// `Player.usedGalaxyPearl` — bitsByte22 bit 3 (`MessageBuffer.cs:377`).
    pub used_galaxy_pearl: bool,
    /// `Player.usedGummyWorm` — bitsByte22 bit 4 (`MessageBuffer.cs:378`).
    pub used_gummy_worm: bool,
    /// `Player.usedAmbrosia` — bitsByte22 bit 5 (`MessageBuffer.cs:379`).
    pub used_ambrosia: bool,
    /// `Main.player[id].chatOverhead` (`Player.cs:784`): `ChatHelper.DisplayMessage`
    /// arms it for EVERY author byte < 255 (`ChatHelper.cs:86-87`), so a
    /// remote-authored line puts a bubble over that peer. Not a wire field;
    /// ticked per fixed step by `world_sim::player::update_player`
    /// (`Player.cs:24732-24735`).
    pub chat_overhead: crate::player::OverheadMessage,
    /// The peer's last accepted `4 PlayerInfo` (`MessageBuffer.cs:320-380`
    /// stores the whole identity on `Main.player[id]`): `SyncOnePlayer`
    /// replays it to a joiner (`NetMessage.cs:3020`). `None` = nothing
    /// received yet (the render/broadcast code falls back to the defaults).
    pub info: Option<PlayerInfo>,
}

impl Default for PlayerNet {
    /// The field defaults the C# player ctor carries for the synced subset
    /// (`Player.cs:1546`'s `stealth = 1f`, `:2992`'s -1 attack target, the
    /// ctor's `statLife = statLifeMax = 100`, `statManaMax = 20`,
    /// `direction = 1`, and `SpawnX = SpawnY = -1` at `Player.cs:2460-2462`);
    /// everything else stays zeroed (AUDIT a14-n04-2). AUDIT 18/a18-201:
    /// spawn_x/spawn_y are -1, not 0, so an unset spawn fails the
    /// `spawn_x >= 0 && spawn_y >= 0` guard in netglue instead of snapping
    /// the peer to tile (0, 0).
    fn default() -> Self {
        Self {
            id: 0,
            name: String::new(),
            x: 0.0,
            y: 0.0,
            vx: 0.0,
            vy: 0.0,
            hp: 100,
            max_hp: 100,
            stat_defense: 0,
            stat_life_max2: 100,
            facing: 1,
            selected: 0,
            on_ground: false,
            leg_frame: 0,
            body_frame: 0,
            off_x: 0.0,
            off_y: 0.0,
            inventory: HashMap::new(),
            buffs: Vec::new(),
            buff_time: Vec::new(),
            flame_ring_scale: 1.0,
            flame_ring_rot: 0.0,
            chest: None,
            petting: false,
            pet_small: false,
            control_flags_a: BitsByte::new(),
            control_flags_b: BitsByte::new(),
            control_flags_c: BitsByte::new(),
            control_flags_d: BitsByte::new(),
            camera_target: None,
            grav_dir: 1.0,
            mount_type: 0,
            hostile: false,
            team: 0,
            spawn_x: -1,
            spawn_y: -1,
            respawn_timer: 0,
            deaths_pve: 0,
            deaths_pvp: 0,
            dead: false,
            show_last_death: false,
            last_death_position: None,
            last_death_time: None,
            difficulty: 0,
            skin_variant: 0,
            voice_variant: 1,
            voice_pitch_offset: 0.0,
            hair: 0,
            hair_dye: 0,
            hide_visible_accessory: 0,
            hide_misc: 0,
            hair_color: Rgb(0, 0, 0),
            skin_color: Rgb(0, 0, 0),
            eye_color: Rgb(0, 0, 0),
            shirt_color: Rgb(0, 0, 0),
            under_shirt_color: Rgb(0, 0, 0),
            pants_color: Rgb(0, 0, 0),
            shoe_color: Rgb(0, 0, 0),
            extra_accessory: false,
            unlocked_super_cart: false,
            enabled_super_cart: false,
            used_aegis_fruit: false,
            talk_npc: None,
            mana: 0,
            max_mana: 20,
            angler_quests_finished: 0,
            golfer_score: 0,
            stealth: 1.0,
            emote_time: 0,
            last_portal_color_index: 0,
            minion_rest_target_point: (0.0, 0.0),
            minion_attack_target_npc: -1,
            luck: None,
            derived_luck: 0.0,
            trackers: None,
            loadout: None,
            host: false,
            spectating: -1,
            counts_as_host: false,
            zone: PlayerZone {
                player_id: 0,
                zone1: BitsByte::new(),
                zone2: BitsByte::new(),
                zone3: BitsByte::new(),
                zone4: BitsByte::new(),
                zone5: BitsByte::new(),
                town_npcs: 0,
            },
            item_rotation: 0.0,
            item_animation: 0,
            item_animation_max: 0,
            reuse_delay: 0,
            channel: false,
            immune_alpha: 0,
            dodge_kind: 0,
            immune_time: 0,
            immune: false,
            dead_time: 0,
            active: false,
            immune_no_blink: false,
            wet: false,
            wet_count: 0,
            lava_wet: false,
            fall_start: 0,
            fall_start2: 0,
            brain_of_confusion_dodge_animation_counter: 0,
            teleport_time: 0.0,
            teleport_style_id: 0,
            teleport_tick: 0,
            unlocked_biome_torches: false,
            using_biome_torches: false,
            happy_fun_torch_time: false,
            ate_artisan_bread: false,
            used_aegis_crystal: false,
            used_arcane_crystal: false,
            used_galaxy_pearl: false,
            used_gummy_worm: false,
            used_ambrosia: false,
            info: None,
            chat_overhead: crate::player::OverheadMessage::default(),
        }
    }
}

impl PlayerNet {
    /// The peer's buff `buff_type` is live: C# reads a buff slot only while
    /// `buffType[j] > 0 && buffTime[j] > 0` (`Player.cs:9942`). A record built
    /// with a bare `buffs` list (no times) keeps the id match.
    pub fn has_live_buff(&self, buff_type: u16) -> bool {
        match self.buffs.iter().position(|b| *b == buff_type) {
            Some(i) => self.buff_time.get(i).is_none_or(|t| *t > 0),
            None => false,
        }
    }

    /// `Player.getRect()` (`Player.cs:42518-42521`: `new Rectangle((int)position.X,
    /// (int)position.Y, width, height)`) for the unsimulated peer.
    /// `ResizeHitbox` (`Player.cs:29450-29465`) gives every active slot
    /// `width = 20`, `height = 42` (`player::WIDTH`/`HEIGHT`, the local
    /// player's live `p.width`/`p.height`), overridden by the mount's
    /// `PlayerSize` delegate while `mount.Active` (`control_flags_b` bit 7,
    /// `MessageBuffer.cs:1039`) — the port's row is
    /// `mount::MountData::player_size_override`. The peer has no sim, so the
    /// size comes from the synced mount type.
    pub fn hitbox(&self) -> (i32, i32, i32, i32) {
        let (mut w, mut h) = (crate::player::WIDTH, crate::player::HEIGHT);
        if self.control_flags_b.get(7) {
            if let Some((mw, mh)) = crate::mount::mount_data(self.mount_type as i32)
                .and_then(|d| d.player_size_override)
            {
                w = mw;
                h = mh;
            }
        }
        (self.x as i32, self.y as i32, w as i32, h as i32)
    }

    /// `Player.UpdateTeleportVisuals`'s per-fixed-tick decay
    /// (`Player.cs:16715-16772`) for the unsimulated peer, applied lazily
    /// over the `now_tick.wrapping_sub(self.teleport_tick)` world steps since
    /// the latch (`now_tick` = `App::game_update_count`, one increment per
    /// executed `DoUpdateInWorld` step). Style 4: guard `teleportTime > 0`,
    /// subtract 0.02 before the dust gate, subtract 0.005 at the tail; styles
    /// 2/3 pin 0.005 then fall to 0; every other style decays 0.005.
    pub fn teleport_time_at(&self, now_tick: u32) -> f32 {
        let mut t = self.teleport_time;
        if !(t > 0.0) {
            return t;
        }
        for _ in 0..now_tick.wrapping_sub(self.teleport_tick) {
            if self.teleport_style_id == 2 || self.teleport_style_id == 3 {
                t = 0.005;
            } else if self.teleport_style_id == 4 {
                t -= 0.02;
            }
            t -= 0.005;
            if !(t > 0.0) {
                break;
            }
        }
        t
    }

    /// The `PlayerItemSlotID.Armor0..19` block's wire indices
    /// (`PlayerItemSlotID.cs`; the port's `player_item_slot::ARMOR_0` is
    /// private to netglue, so the constant is repeated here with the same
    /// citation). The functional accessories the paladin loops read live at
    /// the block's slots 3..10.
    const ARMOR_0: i16 = 59;

    /// `PlayerItemSlotID.Loadout1_Armor_0` (`PlayerItemSlotID.cs:186-191`):
    /// Loadout1/2/3 armour blocks start at 900/930/960 (20 armour + 10 dye
    /// per loadout). The `GetEffectiveArmor` fallback reads them (`Player.cs:
    /// 5687-5707`).
    const LOADOUT_ARMOR_0: i16 = 900;
    const LOADOUT_STRIDE: i16 = 30;

    /// `Player.hasPaladinShield` for a remote peer, derived from its synced
    /// inventory: a worn Paladin's/Frozen/Hero shield (938/3997/3998,
    /// `ApplyEquipFunctional` `Player.cs:15449-15454`) in a functional slot
    /// (3..10, the `UpdateEquips` loop) while above 25% life. The `GetEffectiveArmor`
    /// fallback (`Player.cs:5687-5707`) applies: when the worn armour slot is
    /// air, the first non-air favourited loadout item for that slot is used
    /// instead.
    /// The C# gate is `if ((float)statLife > (float)statLifeMax2 * 0.25f)`
    /// (`Player.cs:15452`); `statLifeMax2` (equipment/buff bonuses) is carried
    /// on the port's `13 PlayerState` extension as `stat_life_max2` (c7087),
    /// falling back to the synced `statLifeMax` (`max_hp`) when the extension
    /// is absent / zero. The C# also calls `IsItemSlotUnlockedAndUsable(m)`
    /// before each functional slot, which the port cannot model from the
    /// synced inventory. The port does not simulate remote equips, so the flag
    /// is re-derived from the `5 PlayerInventory` copies.
    pub fn paladin_shield(&self) -> bool {
        let life_max2 = if self.stat_life_max2 > 0 {
            self.stat_life_max2
        } else {
            self.max_hp
        };
        if !(self.hp as f32 > life_max2 as f32 * 0.25) {
            return false;
        }
        // `Item.IsAir` is `type <= 0 || stack <= 0` (`Item.cs:379-389`).
        (3i16..10).any(|s| {
            let worn = self
                .inventory
                .get(&(Self::ARMOR_0 + s))
                .filter(|it| it.kind > 0 && it.stack > 0);
            let effective = worn.or_else(|| {
                // `GetEffectiveArmor`: the first favourited non-air loadout
                // item for the slot, in Loadout1→3 order.
                (0..3i16).find_map(|i| {
                    self.inventory
                        .get(&(Self::LOADOUT_ARMOR_0 + i * Self::LOADOUT_STRIDE + s))
                        .filter(|it| it.favorited && it.kind > 0 && it.stack > 0)
                })
            });
            effective.is_some_and(|it| matches!(it.kind, 938 | 3997 | 3998))
        })
    }
}

/// `msg 13 PlayerState`'s body (`NetMessage.cs:452-519`): the player id, four
/// BitsByte groups, the selected item, the full-float position and the
/// conditional velocity/mount/potion/camera bodies — all verbatim, in the C#
/// gate order (`:498-514`: velocity b2, mount b7, potion c6, camera d5). The
/// port stores the mount/potion/camera values but simulates none of them
/// (the reader's `SetMount`/potion/camera arms are S1-I-4); the trailing
/// `on_ground` (1) + `leg_frame` (4) + `body_frame` (4) + `hp` (4) +
/// `max_hp` (4) + `team` (4) + `dead` (1) + `stat_life_max2` (4) = 26
/// port-only bytes are the
/// two-client extension — the C# derives them from each peer's local
/// simulation, which the port does not run for remote players (deviation in
/// `docs/ANALYSIS.md`). A vanilla 1.4.6.2 `13` ends at the camera tail
/// (`NetMessage.cs:511-514`, `MessageBuffer.cs:1103-1111`); the extension
/// is therefore optional on read and defaults when absent (AUDIT
/// 18/a18-013). An absent extension leaves every extension field zero; use
/// [`PlayerState::has_extension`] to tell "not sent" from the values (c6958).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayerState {
    pub player_id: u8,
    /// bitsByte21: controlUp/Down/Left/Right/Jump/UseItem/direction==1/controlDash.
    pub flags_a: BitsByte,
    /// bitsByte22: pulley/pulley2/velocity!=0/vortexStealth/gravDir/shieldRaised/ghost/mount.
    pub flags_b: BitsByte,
    /// bitsByte23: hoveringUp/voidVault/sitting/downedDD2/petting/petSmall/potionReturn/hoveringDown.
    pub flags_c: BitsByte,
    /// bitsByte24: sleeping/autoReuse/controlDownHold/operatingEntity/controlUseTile/cameraTarget/lastUseSuccess/snapStone.
    pub flags_d: BitsByte,
    pub selected_item: u8,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    /// `(ushort)mount.Type`, gated by flags_b bit 7 (`NetMessage.cs:502-505`;
    /// the reader `SetMount`/`Dismount`, `MessageBuffer.cs:1073-1080`).
    pub mount_type: u16,
    /// `PotionOfReturnOriginalUsePosition`, gated by flags_c bit 6
    /// (`NetMessage.cs:506-510`; reader `MessageBuffer.cs:1081-1090`).
    pub potion_use: (f32, f32),
    /// `PotionOfReturnHomePosition`, the second Vector2 of the same gate.
    pub potion_home: (f32, f32),
    /// `netCameraTarget`, gated by flags_d bit 5 (`NetMessage.cs:511-514`;
    /// reader `MessageBuffer.cs:1103`).
    pub camera_target: (f32, f32),
    // ---- port extension: the render fields the C# derives locally ----
    pub on_ground: bool,
    pub leg_frame: u32,
    pub body_frame: u32,
    pub hp: i32,
    pub max_hp: i32,
    /// `Player.team` — the C# syncs it via `45 TeamChange`; the port also
    /// rides it on the snapshot so a relayed `13` refreshes the peer loops
    /// without waiting for a team message (two-client extension).
    pub team: i32,
    /// `Player.dead` — the C# derives it from its own simulation
    /// (`respawnTimer > 0`, `MessageBuffer.cs:915-918`); the snapshot carries
    /// it for the paladin peer loops (two-client extension).
    pub dead: bool,
    /// `Player.statLifeMax2` — the peer's EFFECTIVE max life (buff/equip
    /// headroom), carried from the owning client so remote heals clamp like
    /// `MessageBuffer.cs:3126-3129` (two-client extension, c2744-c2746).
    pub stat_life_max2: i32,
}

impl PlayerState {
    /// True when the port-only 22-byte render extension was present on the
    /// wire (or carried by a locally built snapshot). An absent extension
    /// (`read_from`'s `remaining() == 0` branch, vanilla 1.4.6.2 `13`) leaves
    /// every extension field zero; a real extension always carries the
    /// player's life (`max_hp >= 20`, `16 PlayerLife`'s floor), so any
    /// non-zero extension field means the tail was present (c6958). Callers
    /// must not copy `hp/max_hp/team/dead/on_ground/leg_frame/body_frame`
    /// into an existing peer record when this is false.
    pub fn has_extension(&self) -> bool {
        self.hp > 0
            || self.max_hp > 0
            || self.team != 0
            || self.dead
            || self.on_ground
            || self.leg_frame != 0
            || self.body_frame != 0
            || self.stat_life_max2 != 0
    }

    fn write_to(&self, w: NetWriter) -> NetWriter {
        let mut w = w
            .u8(self.player_id)
            .bitsbyte(self.flags_a)
            .bitsbyte(self.flags_b)
            .bitsbyte(self.flags_c)
            .bitsbyte(self.flags_d)
            .u8(self.selected_item)
            .f32(self.x)
            .f32(self.y);
        // `velocity != Vector2.Zero` gate (`NetMessage.cs:498-501`).
        if self.flags_b.get(2) {
            w = w.f32(self.vx).f32(self.vy);
        }
        // `mount.Active` gate (`NetMessage.cs:502-505`): (ushort)mount.Type.
        if self.flags_b.get(7) {
            w = w.u16(self.mount_type);
        }
        // `PotionOfReturnOriginalUsePosition.HasValue` gate
        // (`NetMessage.cs:506-510`): TWO Vector2s, use then home.
        if self.flags_c.get(6) {
            w = w
                .f32(self.potion_use.0)
                .f32(self.potion_use.1)
                .f32(self.potion_home.0)
                .f32(self.potion_home.1);
        }
        // `netCameraTarget.HasValue` gate (`NetMessage.cs:511-514`).
        if self.flags_d.get(5) {
            w = w.f32(self.camera_target.0).f32(self.camera_target.1);
        }
        // The port's render extension (two-client only; see the struct doc).
        w.bool(self.on_ground)
            .u32(self.leg_frame)
            .u32(self.body_frame)
            .i32(self.hp)
            .i32(self.max_hp)
            .i32(self.team)
            .bool(self.dead)
            .i32(self.stat_life_max2)
    }

    fn read_from(r: &mut NetReader) -> Option<Self> {
        let player_id = r.u8()?;
        let flags_a = r.bitsbyte()?;
        let flags_b = r.bitsbyte()?;
        let flags_c = r.bitsbyte()?;
        let flags_d = r.bitsbyte()?;
        let selected_item = r.u8()?;
        let x = r.f32()?;
        let y = r.f32()?;
        // `MessageBuffer.cs:1046-1049`: the velocity stays Zero without bit 2.
        let (vx, vy) = if flags_b.get(2) {
            (r.f32()?, r.f32()?)
        } else {
            (0.0, 0.0)
        };
        // `MessageBuffer.cs:1073-1080`: SetMount(type) or Dismount — the port
        // stores the type only (no mount sim yet), 0 = dismounted.
        let mount_type = if flags_b.get(7) { r.u16()? } else { 0 };
        // `MessageBuffer.cs:1081-1090`: the two Vector2s or both null.
        let (potion_use, potion_home) = if flags_c.get(6) {
            ((r.f32()?, r.f32()?), (r.f32()?, r.f32()?))
        } else {
            ((0.0, 0.0), (0.0, 0.0))
        };
        // `MessageBuffer.cs:1103`: netCameraTarget or null — read AFTER the
        // sleeping/autoreuse/... flag copies but at this wire position.
        let camera_target = if flags_d.get(5) {
            (r.f32()?, r.f32()?)
        } else {
            (0.0, 0.0)
        };
        // The 22-byte render extension is port-only: a vanilla 1.4.6.2 `13`
        // ends at the camera tail (`NetMessage.cs:511-514`,
        // `MessageBuffer.cs:1103-1111`), so an absent tail defaults the
        // fields instead of dropping the packet (AUDIT 18/a18-013). A
        // partial tail fails the reads below and drops the frame.
        let (on_ground, leg_frame, body_frame, hp, max_hp, team, dead) = if r.remaining() == 0 {
            (false, 0, 0, 0, 0, 0, false)
        } else {
            (
                r.bool()?,
                r.u32()?,
                r.u32()?,
                r.i32()?,
                r.i32()?,
                r.i32()?,
                r.bool()?,
            )
        };
        // c2744-c2746: the 4-byte `stat_life_max2` tail (26-byte extension);
        // an older 22-byte tail falls back to the base `max_hp`.
        let stat_life_max2 = if r.remaining() >= 4 {
            r.i32()?
        } else {
            max_hp
        };
        Some(Self {
            player_id,
            flags_a,
            flags_b,
            flags_c,
            flags_d,
            selected_item,
            x,
            y,
            vx,
            vy,
            mount_type,
            potion_use,
            potion_home,
            camera_target,
            on_ground,
            leg_frame,
            body_frame,
            hp,
            max_hp,
            team,
            dead,
            stat_life_max2,
        })
    }
}

/// `msg 23 NPCInfo`'s body (`NetMessage.cs:692-770`, read at
/// `MessageBuffer.cs:1615-1757`) — the verbatim C# layout: the slot byte, the
/// generation byte (bumped on a kind change so the client re-creates the
/// slot, the C#'s `existing.generation != generation` spawn test), the
/// SyncAnchor-offset position, the velocity, the `(ushort)target`, the two
/// flag bytes, the flag-gated `ai[0..4]` floats, the `(short)netID`, then the
/// optional player-count byte, difficulty float, width-switched life and the
/// catchable-kind `releaseOwner` byte. `x`/`y` are the RAW WIRE vector
/// `npc.position + nPC.Size * NPCID.Sets.SyncAnchor[type]` (`NetMessage.cs:697`;
/// `NPCID.cs:4823`: only kind 50, King Slime, is non-zero): the builder
/// (`netglue::npc_info_of`) adds the live `npc.size() * anchor` and the
/// client subtracts its own current NPC `Size * anchor` at apply time
/// (`MessageBuffer.cs:1687-1699`), exactly like the C#.
/// `statsAreScaledForThisManyPlayers` (flags2 b0): the host's active-player
/// count when the NPC's stats were scaled for multiplayer, written as its own
/// byte after the netID (`NetMessage.cs:718`, `:732-735`). The client feeds it
/// back into `SetDefaults` as `playerCountForMultiplayerDifficultyOverride`
/// (`MessageBuffer.cs:1641-1645`), which `ScaleStats_ByPlayerCount` consumes
/// (`NPC.cs:18200-18202`). 1 = no multiplayer scaling (the bit stays clear).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NpcInfo {
    /// The host's NPC slot index (`whoAmI`).
    pub slot: u8,
    /// Bumped on a kind change / fresh spawn → the client re-creates the slot.
    pub generation: u8,
    /// `spawnNeedsSyncing` (flags2 b3) — a full-create for a slot the client
    /// already has.
    pub spawn: bool,
    /// `(short)npc.netID` (`NetMessage.cs:705`, `:731`) — the C# NPC type, i.e.
    /// `wire_net_id`, NOT the port's `to_u16` protocol id.
    pub kind: i16,
    /// `statsAreScaledForThisManyPlayers` (flags2 b0, `NetMessage.cs:718`):
    /// `> 1` sets the bit and appends the byte (`:732-735`); the client
    /// re-applies it through `ScaleStats_ByPlayerCount` (`NPC.cs:18200-18202`).
    pub stats_scaled_for_players: u8,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    /// The `(ushort)target` (`NetMessage.cs:699`); the port's `Npc.target`
    /// sentinel is 255 (`NPC.cs:8539`'s `ClearTarget`).
    pub target: u16,
    /// flags1 b0: `direction > 0`.
    pub dir_right: bool,
    /// flags1 b1: `directionY > 0`.
    pub dir_y_down: bool,
    /// flags1 b6: `spriteDirection > 0`.
    pub sprite_right: bool,
    /// flags1 b7: `life == lifeMax` → the life block is omitted. Decoded from
    /// the wire; `write_to` derives the bit from `hp`/`life_max`
    /// (`NetMessage.cs:700-704`, `:715`) instead of trusting this field.
    pub life_full: bool,
    pub hp: i32,
    /// `lifeMax` — the width byte's selector (`NetMessage.cs:743-750`:
    /// `> 32767` → 4, `> 127` → 2, else 1), NOT the current life. The wire
    /// does not carry the scaled `lifeMax`: on decode this is the pre-scale
    /// kind row (re-encode default only). The client's local scaled `lifeMax`
    /// is resolved at apply time from the NPC built with the wire
    /// `difficulty` / `stats_scaled_for_players` (`SetDefaults` + `ScaleStats`,
    /// `MessageBuffer.cs:1667-1671`, `:1709-1712`, `netglue::npc_from_net`).
    pub life_max: i32,
    /// `ai[0..4]` (`NPC.maxAI = 4`, `NPC.cs:95158`): flags1 b2..b5 gate one
    /// float each, written in index order between flags2 and the netID
    /// (`NetMessage.cs:707-715`, `:724-730`).
    pub ai: [f32; 4],
    /// `SpawnedFromStatue` (flags2 b1, `NetMessage.cs:719`): the client zeroes
    /// the coin value (`MessageBuffer.cs:1735-1739`).
    pub spawned_from_statue: bool,
    /// `difficulty` (flags2 b2): written only when `!= 1f`
    /// (`NetMessage.cs:720`, `:736-739`).
    pub difficulty: f32,
    /// flags2 b4: `spawnNeedsSyncing && shimmerTransparency > 0f`
    /// (`NetMessage.cs:722`); the client sets `shimmerTransparency = 1f`
    /// (`MessageBuffer.cs:1740-1743`).
    pub shimmer: bool,
    /// `releaseOwner` — the trailing byte, present only for
    /// `Main.npcCatchable[kind]` kinds (`NetMessage.cs:765-768`,
    /// `MessageBuffer.cs:1748-1751`). 255 = unowned.
    pub release_owner: u8,
}

impl NpcInfo {
    /// `NPCID.Sets.SyncAnchor` (`ID/NPCID.cs:4823`): the only non-zero row is
    /// vanilla type 50 (King Slime) → `(0.5, 1)`. The offset is
    /// `Size * anchor` (`NetMessage.cs:697` / `MessageBuffer.cs:1687`) over
    /// the NPC's **live** box: for King Slime that is the `AI_015_KingSlime`
    /// width/height (`NPC.cs:43863-43876` — the hp ratio times the teleport
    /// `num` and the good-world `num2`, int-truncated), so callers pass the
    /// sender's live `npc.size()` on write and the client NPC's current box
    /// on read instead of re-deriving a box from hp (AUDIT 4 c6960-c6977).
    pub(crate) fn sync_anchor_px(kind: i16, size: (f32, f32)) -> (f32, f32) {
        match crate::npc::kind_from_wire_id(kind.max(0)) {
            Some(k) if k == crate::npc::NpcKind::KingSlime => (size.0 * 0.5, size.1),
            _ => (0.0, 0.0),
        }
    }

    /// `Main.npcCatchable[type]` (`Main.cs:9326-9418`) keyed on the vanilla
    /// type — the wire `kind` IS that type (`NetMessage.cs:705` writes
    /// `npc.netID`, `:759` gates on `NPCID.Count`).
    fn catchable(kind: i16) -> bool {
        kind >= 0
            && (kind as usize) < crate::npc::NpcKind::CS_ID_COUNT
            && crate::bug_net::npc_catchable(kind as i32)
    }

    fn write_to(&self, w: NetWriter) -> NetWriter {
        let mut flags1 = BitsByte::new();
        flags1.set(0, self.dir_right);
        flags1.set(1, self.dir_y_down);
        // b2..b5: the ai[] presence bits (`NetMessage.cs:704-707`).
        for i in 0..4 {
            flags1.set(i + 2, self.ai[i] != 0.0);
        }
        flags1.set(6, self.sprite_right);
        // `NetMessage.cs:700-704`, `:715`: `num2 = nPC.life; if (!nPC.active)
        // num2 = 0; bitsByte2[7] = num2 == nPC.lifeMax` — the full-health bit
        // is derived from life == lifeMax, not an independent flag. A decoded
        // full-health body carries `hp = -1` ("keep local lifeMax"), which
        // counts as full so the re-encode stays byte-identical.
        let life_full = self.hp < 0 || self.hp == self.life_max;
        flags1.set(7, life_full);
        let mut flags2 = BitsByte::new();
        // b0 `statsAreScaledForThisManyPlayers > 1`: `NetMessage.cs:718`.
        flags2.set(0, self.stats_scaled_for_players > 1);
        flags2.set(1, self.spawned_from_statue);
        flags2.set(2, self.difficulty != 1.0);
        flags2.set(3, self.spawn);
        flags2.set(4, self.spawn && self.shimmer);
        // `NetMessage.cs:697`: `x`/`y` already are the wire vector
        // `position + Size * SyncAnchor[type]` — the builder
        // (`netglue::npc_info_of`) added the live anchor; the codec carries
        // it verbatim.
        let mut w = w
            .u8(self.slot)
            .u8(self.generation)
            .f32(self.x)
            .f32(self.y)
            .f32(self.vx)
            .f32(self.vy)
            .u16(self.target)
            .bitsbyte(flags1)
            .bitsbyte(flags2);
        // The ai floats, in index order, BEFORE the netID
        // (`NetMessage.cs:724-730`).
        for i in 0..4 {
            if self.ai[i] != 0.0 {
                w = w.f32(self.ai[i]);
            }
        }
        w = w.i16(self.kind);
        // `NetMessage.cs:731-735`: the player-count byte right after the
        // netID, only when the b0 flag is set.
        if self.stats_scaled_for_players > 1 {
            w = w.u8(self.stats_scaled_for_players);
        }
        if self.difficulty != 1.0 {
            w = w.f32(self.difficulty);
        }
        // The width-switched life block (`NetMessage.cs:740-764`): the width
        // byte is chosen by lifeMax, skipped when the NPC is at full health.
        if !life_full {
            let hp = self.hp.max(0);
            if self.life_max > 32767 {
                w = w.u8(4).i32(hp);
            } else if self.life_max > 127 {
                w = w.u8(2).i16(hp as i16);
            } else {
                w = w.u8(1).i8(hp as i8);
            }
        }
        if Self::catchable(self.kind) {
            w = w.u8(self.release_owner);
        }
        w
    }

    fn read_from(r: &mut NetReader) -> Option<Self> {
        let slot = r.u8()?;
        let generation = r.u8()?;
        let x = r.f32()?;
        let y = r.f32()?;
        let vx = r.f32()?;
        let vy = r.f32()?;
        let target = r.u16()?;
        let flags1 = r.bitsbyte()?;
        let flags2 = r.bitsbyte()?;
        let mut ai = [0.0f32; 4];
        for i in 0..4 {
            if flags1.get(i + 2) {
                ai[i] = r.f32()?;
            }
        }
        let kind = r.i16()?;
        // flags2 b0: the player-count byte (`MessageBuffer.cs:1641-1645`) —
        // kept, the client re-applies it as the `SetDefaults` override
        // (`MessageBuffer.cs:1667-1671`).
        let stats_scaled_for_players = if flags2.get(0) { r.u8()? } else { 1 };
        let difficulty = if flags2.get(2) { r.f32()? } else { 1.0 };
        let hp = if flags1.get(7) {
            -1 // full health: the client keeps its local lifeMax
        } else {
            match r.u8()? {
                2 => r.i16()? as i32,
                4 => r.i32()?,
                _ => r.i8()? as i32,
            }
        };
        let release_owner = if Self::catchable(kind) { r.u8()? } else { 255 };
        // The wire vector is carried RAW (`position + Size * anchor`,
        // `NetMessage.cs:697`); the client subtracts its own current NPC's
        // `SyncAnchor * Size` at apply time (`MessageBuffer.cs:1687-1699`,
        // `netglue`'s `case 23` arm) — neither the live box nor the hp ratio
        // belongs in the codec (AUDIT 4 c6960-c6977). The wire does not carry
        // the scaled `lifeMax`: the re-encode width selector falls back to the
        // pre-scale kind row, while the client resolves the local scaled
        // `lifeMax` from the NPC built with the wire `difficulty` and
        // `stats_scaled_for_players` (`MessageBuffer.cs:1667-1671`,
        // `:1709-1712`).
        let life_max = crate::npc::kind_from_wire_id(kind.max(0))
            .map(|k| k.max_hp())
            .unwrap_or(1);
        Some(Self {
            slot,
            generation,
            spawn: flags2.get(3),
            kind,
            stats_scaled_for_players,
            x,
            y,
            vx,
            vy,
            target,
            dir_right: flags1.get(0),
            dir_y_down: flags1.get(1),
            sprite_right: flags1.get(6),
            life_full: flags1.get(7),
            hp,
            life_max,
            ai,
            spawned_from_statue: flags2.get(1),
            difficulty,
            shimmer: flags2.get(4),
            release_owner,
        })
    }
}

/// `msg 21 ItemDrop`'s body (`NetMessage.cs:652-676`): the slot, the
/// position/velocity, the stack, the prefix, the flag byte and the type, plus
/// the conditional shimmer fields and the bit-3 enemy-grab tail byte
/// (S1-I-1 wave I). C#'s `noBroadcast`/`instanced` split and
/// the slot-400 spawn request are the M6-NET-5 follow-ups (deviation in
/// `docs/ANALYSIS.md`). W4-g15 lane 5 — the flag bit 3 `enemyGrabDelayTime`
/// conditional byte (`NetMessage.cs:652`/`:665-668`, the clamp 0..255) is
/// now carried; the `90` instanced-loot variant (the same body + the
/// client's `instanced = true` / `reservedFor = myPlayer`,
/// `MessageBuffer.cs:1489-1493`) stays the g52b pre-switch gap.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ItemState {
    pub slot: i16,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub stack: i16,
    pub prefix: u8,
    pub kind: i16,
    pub shimmered: bool,
    pub shimmer_time: f32,
    /// `WorldItem.enemyGrabDelayTime` clamped 0..255 (`NetMessage.cs:667`);
    /// the flag bit 3 carries its presence. W4-g15 lane 5.
    /// `WorldItem.enemyGrabDelayTime` (`WorldItem.cs:28`) — the monster-grab
    /// lock (`:405`); bit 3 carries it clamped to a byte
    /// (`NetMessage.cs:652`/`:665-668`, S1-I-1 wave I).
    pub enemy_grab_delay: u8,
    /// `NewItemOwnership` — the `number2` byte's low two bits
    /// (`NetMessage.cs:656`, read back as `(byte)bitsByte31 & 3`,
    /// `MessageBuffer.cs:1553`). 1 = the drop owns the slot-400 spawn
    /// request, 2 = the "assign to me" half; 0 = plain broadcast.
    pub ownership: u8,
}

impl ItemState {
    fn write_to(&self, w: NetWriter) -> NetWriter {
        // `NetMessage.cs:646-669`: bit 2 shimmer, bit 3 enemyGrabDelayTime.
        let mut flags = BitsByte::new();
        // `:656` — `BitsByte bitsByte4 = (byte)number2` (the ownership bits).
        flags.set(0, self.ownership & 1 != 0);
        flags.set(1, self.ownership & 2 != 0);
        flags.set(2, self.shimmered || self.shimmer_time > 0.0);
        // `NetMessage.cs:652` — bit 3 carries the enemy-grab delay presence.
        flags.set(3, self.enemy_grab_delay > 0);
        let w = w
            .i16(self.slot)
            .f32(self.x)
            .f32(self.y)
            .f32(self.vx)
            .f32(self.vy)
            .i16(self.stack)
            .u8(self.prefix)
            .bitsbyte(flags)
            .i16(self.kind);
        let w = if self.shimmered || self.shimmer_time > 0.0 {
            w.bool(self.shimmered).f32(self.shimmer_time)
        } else {
            w
        };
        // `NetMessage.cs:665-668` — the conditional enemy-grab byte.
        // `:665-668` — `(byte)MathHelper.Clamp(enemyGrabDelayTime, 0f, 255f)`;
        // the field is already the clamped byte on this struct.
        if self.enemy_grab_delay > 0 {
            w.u8(self.enemy_grab_delay)
        } else {
            w
        }
    }

    fn read_from(r: &mut NetReader) -> Option<Self> {
        let slot = r.i16()?;
        let x = r.f32()?;
        let y = r.f32()?;
        let vx = r.f32()?;
        let vy = r.f32()?;
        let stack = r.i16()?;
        let prefix = r.u8()?;
        let flags = r.bitsbyte()?;
        let kind = r.i16()?;
        let (shimmered, shimmer_time) = if flags.get(2) {
            (r.bool()?, r.f32()?)
        } else {
            (false, 0.0)
        };
        // `MessageBuffer.cs:1459` — the conditional enemy-grab byte.
        // `MessageBuffer.cs:1455`/`:1459` — bit 3's conditional tail byte.
        let enemy_grab_delay = if flags.get(3) { r.u8()? } else { 0 };
        // `MessageBuffer.cs:1553` — `(byte)bitsByte31 & 3` = NewItemOwnership.
        let ownership = u8::from(flags.get(0)) | (u8::from(flags.get(1)) << 1);
        Some(Self {
            slot,
            x,
            y,
            vx,
            vy,
            stack,
            prefix,
            kind,
            shimmered,
            shimmer_time,
            enemy_grab_delay,
            ownership,
        })
    }
}

/// `msg 22 ItemOwner`'s body (`NetMessage.cs:681-691`): the reservation.
/// Server→client only; the varints are the C# 7-bit encodings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ItemOwner {
    pub slot: i16,
    /// `playerIndexTheItemIsReservedFor` (255 = none).
    pub reserved_for: u8,
    /// `timeToKeepReservation` in ticks.
    pub hold: u32,
    pub grab_delay_player: u8,
    pub grab_delay: u32,
    pub x: f32,
    pub y: f32,
}

impl ItemOwner {
    fn write_to(&self, w: NetWriter) -> NetWriter {
        w.i16(self.slot)
            .u8(self.reserved_for)
            .u7(self.hold)
            .u8(self.grab_delay_player)
            .u7(self.grab_delay)
            .f32(self.x)
            .f32(self.y)
    }

    fn read_from(r: &mut NetReader) -> Option<Self> {
        let slot = r.i16()?;
        let reserved_for = r.u8()?;
        let hold = r.u7()?;
        let grab_delay_player = r.u8()?;
        let grab_delay = r.u7()?;
        let x = r.f32()?;
        let y = r.f32()?;
        Some(Self {
            slot,
            reserved_for,
            hold,
            grab_delay_player,
            grab_delay,
            x,
            y,
        })
    }
}

/// `msg 5 PlayerInventory`'s item body (`NetMessage.cs:201-225`): the slot
/// index, the stack, the prefix, the type and a `BitsByte` whose bit 0 is
/// `favorited` and bit 1 the server's "blocked slot" indicator
/// (`RestoreToPlayer`'s `flag ? 1 : 0`, `QuickStacking.cs:355`; the client
/// pulses the slot red — the pulse visual is unported, W4-g50).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NetItem {
    pub kind: i16,
    pub stack: i16,
    pub prefix: u8,
    pub favorited: bool,
    /// BitsByte bit 1 — `ItemSlot.IndicateBlockedSlot`'s flag (the 85
    /// quick-stack restore re-send carries it; every other 5 send is 0).
    pub blocked: bool,
}

/// `5 SyncEquipment`'s shared writer body (`NetMessage.cs:205-223`): the
/// writer canonicalises an empty item BEFORE the write —
/// `if (item5.Name == "" || item5.stack == 0 || item5.type == 0)
/// { item5.SetDefaults(0); }` (`:206-209`). `SetDefaults(0)` runs
/// `ResetStats(0)` (zeroes `prefix`, `favorited`, `type` — `Item.cs:41134-41241`)
/// and drops the stack to 0 for air (`Item.cs:40875-40878`), so the wire
/// carries `stack 0, prefix 0, type 0, favorited false`. The port's `NetItem`
/// has no name; `kind == 0` is the air item whose name is empty, so the gate
/// is `kind == 0 || stack == 0`. A NEGATIVE stack does NOT take the gate in
/// C# — only the `num15 < 0 -> 0` write clamp (`:210-215`). The `blocked`
/// bit is the caller's `number3 != 0f` argument (`:222`), not an item field,
/// so `SetDefaults(0)` leaves it set.
fn write_synced_inventory(w: NetWriter, player_id: u8, slot: i16, item: &NetItem) -> NetWriter {
    let item = if item.kind == 0 || item.stack == 0 {
        NetItem {
            kind: 0,
            stack: 0,
            prefix: 0,
            favorited: false,
            blocked: item.blocked,
        }
    } else {
        *item
    };
    w.u8(player_id)
        .i16(slot)
        .i16(item.stack.max(0))
        .u8(item.prefix)
        .i16(item.kind)
        .bitsbyte({
            let mut b = BitsByte::new();
            b.set(0, item.favorited);
            b.set(1, item.blocked);
            b
        })
}

/// `msg 4 PlayerInfo`'s body (`NetMessage.cs:149-200`; the field order and the
/// BitsByte groups are 1:1, including the write-side clamps). Appearance
/// fields the port has no home for yet are carried and defaulted (see
/// `docs/ANALYSIS.md`).
#[derive(Clone, Debug, PartialEq)]
pub struct PlayerInfo {
    /// Server-forced to the sender's slot on read (`MessageBuffer.cs:284-286`).
    pub player_id: u8,
    pub skin_variant: u8,
    pub voice_variant: u8,
    pub voice_pitch_offset: f32,
    pub hair: u8,
    pub name: String,
    pub hair_dye: u8,
    pub hide_visible_accessory: u16,
    pub hide_misc: u8,
    pub hair_color: Rgb,
    pub skin_color: Rgb,
    pub eye_color: Rgb,
    pub shirt_color: Rgb,
    pub under_shirt_color: Rgb,
    pub pants_color: Rgb,
    pub shoe_color: Rgb,
    /// Group 1: difficulty 1 → bit 0, 2 → bit 1, 3 → bit **3**; bit 2 is
    /// `extraAccessory` (`NetMessage.cs:168-181`; the reader re-derives the
    /// same mapping, `MessageBuffer.cs:323-341`).
    pub flags1: BitsByte,
    pub flags2: BitsByte,
    pub flags3: BitsByte,
}

impl PlayerInfo {
    /// The defaults the port sends: the name is the only field with a home
    /// today (`App.player_name`); every appearance field rides the wire as
    /// vanilla-zero until the character milestone lands, except the voice
    /// variant — C# defaults it to 1 and clamps it into 1..4 on read
    /// (`Player.cs:56045`, `:55831`; `MessageBuffer.cs:300`), so 0 would not
    /// be a legal player value.
    pub fn with_name(player_id: u8, name: &str) -> Self {
        Self {
            player_id,
            skin_variant: 0,
            // `Player.voiceVariant` is 1 on a fresh player (`Player.cs:56045`)
            // and load clamps it into 1..4 (`Player.cs:55831`); the reader
            // clamps the same way (`MessageBuffer.cs:300`), so 0 would make
            // every decoded frame differ from the one sent.
            voice_variant: 1,
            voice_pitch_offset: 0.0,
            hair: 0,
            name: name.to_string(),
            hair_dye: 0,
            hide_visible_accessory: 0,
            hide_misc: 0,
            hair_color: Rgb(0, 0, 0),
            skin_color: Rgb(0, 0, 0),
            eye_color: Rgb(0, 0, 0),
            shirt_color: Rgb(0, 0, 0),
            under_shirt_color: Rgb(0, 0, 0),
            pants_color: Rgb(0, 0, 0),
            shoe_color: Rgb(0, 0, 0),
            flags1: BitsByte::new(),
            flags2: BitsByte::new(),
            flags3: BitsByte::new(),
        }
    }

    fn write_to(&self, w: NetWriter) -> NetWriter {
        w.u8(self.player_id)
            .u8(self.skin_variant)
            .u8(self.voice_variant)
            .f32(self.voice_pitch_offset)
            .u8(self.hair)
            .str(&self.name)
            .u8(self.hair_dye)
            .u16(self.hide_visible_accessory)
            .u8(self.hide_misc)
            .rgb(self.hair_color)
            .rgb(self.skin_color)
            .rgb(self.eye_color)
            .rgb(self.shirt_color)
            .rgb(self.under_shirt_color)
            .rgb(self.pants_color)
            .rgb(self.shoe_color)
            .bitsbyte(self.flags1)
            .bitsbyte(self.flags2)
            .bitsbyte(self.flags3)
    }

    fn read_from(r: &mut NetReader) -> Option<Self> {
        let player_id = r.u8()?;
        let skin_variant = r.u8()?;
        let voice_variant = r.u8()?;
        let voice_pitch_offset = r.f32()?;
        let hair = r.u8()?;
        let name = r.str()?;
        let hair_dye = r.u8()?;
        let hide_visible_accessory = r.u16()?;
        let hide_misc = r.u8()?;
        let hair_color = r.rgb()?;
        let skin_color = r.rgb()?;
        let eye_color = r.rgb()?;
        let shirt_color = r.rgb()?;
        let under_shirt_color = r.rgb()?;
        let pants_color = r.rgb()?;
        let shoe_color = r.rgb()?;
        let flags1 = r.bitsbyte()?;
        let flags2 = r.bitsbyte()?;
        let flags3 = r.bitsbyte()?;
        Some(Self {
            player_id,
            // `MathHelper.Clamp(skinVariant, 0, PlayerVariantID.Count - 1)`
            // (`MessageBuffer.cs:298`; `PlayerVariantID.Count = 12`,
            // `ID/PlayerVariantID.cs:55`).
            skin_variant: skin_variant.min(11),
            // `Utils.Clamp(voiceVariant, 1, 4)` (`MessageBuffer.cs:300`).
            voice_variant: voice_variant.clamp(1, 4),
            // NaN → 0, then `Utils.Clamp(voicePitchOffset, -1, 1)`
            // (`MessageBuffer.cs:302-306`).
            voice_pitch_offset: if voice_pitch_offset.is_nan() {
                0.0
            } else {
                voice_pitch_offset.clamp(-1.0, 1.0)
            },
            // `hair >= 228` normalises to 0 (`MessageBuffer.cs:308-311`).
            hair: if hair >= 228 { 0 } else { hair },
            // `ReadString().Trim().Trim()` (`MessageBuffer.cs:312`).
            name: name.trim().to_string(),
            hair_dye,
            hide_visible_accessory,
            hide_misc,
            hair_color,
            skin_color,
            eye_color,
            shirt_color,
            under_shirt_color,
            pants_color,
            shoe_color,
            flags1,
            flags2,
            flags3,
        })
    }
}

/// `WorldGen.TreeTops.SyncSend`'s body: one byte per area
/// (`TreeTopsInfo.cs:45`, `AreaId.Count = 13` at `:34`).
pub const TREE_TOPS_BYTES: usize = 13;

/// `msg 7 WorldInfo`'s body (`NetMessage.cs:226-415`; the read side is
/// `MessageBuffer.cs:498-709`). The field order is 1:1. The background
/// styles, cave backups, tree tops, seed flags and ore tiers all have port
/// homes now; the fields with no home keep vanilla defaults and are listed in
/// `docs/ANALYSIS.md`.
#[derive(Clone, Debug, PartialEq)]
pub struct WorldInfo {
    /// `Main.time` in day ticks (`NetMessage.cs:228`'s `(int)Main.time`).
    pub time: i32,
    pub day_time: bool,
    pub blood_moon: bool,
    pub eclipse: bool,
    pub moon_phase: u8,
    pub max_tiles_x: i16,
    pub max_tiles_y: i16,
    pub spawn_tile_x: i16,
    pub spawn_tile_y: i16,
    pub world_surface: i16,
    pub rock_layer: i16,
    pub world_id: i32,
    pub world_name: String,
    pub game_mode: u8,
    pub unique_id: [u8; 16],
    pub generator_version: u64,
    pub moon_type: u8,
    /// treeBG1..4, corrupt, jungle, snow, hallow, crimson, desert, ocean,
    /// mushroom, underworld — 13 bytes (`NetMessage.cs:247-259`; the reader
    /// applies them as `setBG(0,10,11,12,1..9)`, `MessageBuffer.cs:493-505`).
    pub backgrounds: [u8; 13],
    pub ice_back_style: u8,
    pub jungle_back_style: u8,
    pub hell_back_style: u8,
    pub wind_speed_target: f32,
    pub num_clouds: u8,
    pub tree_x: [i32; 3],
    pub tree_style: [u8; 4],
    pub cave_back_x: [i32; 3],
    pub cave_back_style: [u8; 4],
    pub tree_tops: [u8; TREE_TOPS_BYTES],
    pub max_raining: f32,
    /// The 11 `BitsByte` world-flag groups (`NetMessage.cs:287-392`: the
    /// `bitsByte9`..`bitsByte19` block — `MessageBuffer.cs:560-678`).
    pub world_flags: [BitsByte; 11],
    pub sundial_cooldown: u8,
    pub moondial_cooldown: u8,
    /// Copper, Iron, Silver, Gold, Cobalt, Mythril, Adamantite
    /// (`NetMessage.cs:395-402`).
    pub saved_ore_tiers: [i16; 7],
    pub invasion_type: i8,
    /// 0 without a social API (`NetMessage.cs:403-410`).
    pub lobby_id: u64,
    pub sandstorm_severity: f32,
    /// `ExtraSpawnPointManager.Write(writer, networking: true)`
    /// (`ExtraSpawnPointManager.cs:448-456`: a count byte plus X/Y pairs).
    pub extra_spawn_points: Vec<(i16, i16)>,
    pub dungeon_x: i16,
    pub dungeon_y: i16,
}

impl WorldInfo {
    fn write_to(&self, w: NetWriter) -> NetWriter {
        let mut w = w
            .i32(self.time)
            .bitsbyte({
                let mut b = BitsByte::new();
                b.set(0, self.day_time);
                b.set(1, self.blood_moon);
                b.set(2, self.eclipse);
                b
            })
            .u8(self.moon_phase)
            .i16(self.max_tiles_x)
            .i16(self.max_tiles_y)
            .i16(self.spawn_tile_x)
            .i16(self.spawn_tile_y)
            .i16(self.world_surface)
            .i16(self.rock_layer)
            .i32(self.world_id)
            .str(&self.world_name)
            .u8(self.game_mode);
        // `UniqueId.ToByteArray()` — 16 raw bytes, no length prefix
        // (`NetMessage.cs:243`).
        for b in self.unique_id {
            w = w.u8(b);
        }
        w = w.u64(self.generator_version).u8(self.moon_type);
        for b in self.backgrounds {
            w = w.u8(b);
        }
        w = w
            .u8(self.ice_back_style)
            .u8(self.jungle_back_style)
            .u8(self.hell_back_style)
            .f32(self.wind_speed_target)
            .u8(self.num_clouds);
        for x in self.tree_x {
            w = w.i32(x);
        }
        for s in self.tree_style {
            w = w.u8(s);
        }
        for x in self.cave_back_x {
            w = w.i32(x);
        }
        for s in self.cave_back_style {
            w = w.u8(s);
        }
        for t in self.tree_tops {
            w = w.u8(t);
        }
        w = w.f32(self.max_raining);
        for b in self.world_flags {
            w = w.bitsbyte(b);
        }
        w = w.u8(self.sundial_cooldown).u8(self.moondial_cooldown);
        for ore in self.saved_ore_tiers {
            w = w.i16(ore);
        }
        w = w
            .i8(self.invasion_type)
            .u64(self.lobby_id)
            .f32(self.sandstorm_severity)
            .u8(self.extra_spawn_points.len() as u8);
        for (x, y) in &self.extra_spawn_points {
            w = w.i16(*x).i16(*y);
        }
        w.i16(self.dungeon_x).i16(self.dungeon_y)
    }

    fn read_from(r: &mut NetReader) -> Option<Self> {
        let time = r.i32()?;
        let flags = r.bitsbyte()?;
        let moon_phase = r.u8()?;
        let max_tiles_x = r.i16()?;
        let max_tiles_y = r.i16()?;
        let spawn_tile_x = r.i16()?;
        let spawn_tile_y = r.i16()?;
        let world_surface = r.i16()?;
        let rock_layer = r.i16()?;
        let world_id = r.i32()?;
        let world_name = r.str()?;
        let game_mode = r.u8()?;
        let unique_id: [u8; 16] = r.take(16)?.try_into().ok()?;
        let generator_version = r.u64()?;
        let moon_type = r.u8()?;
        let mut backgrounds = [0u8; 13];
        for b in backgrounds.iter_mut() {
            *b = r.u8()?;
        }
        let ice_back_style = r.u8()?;
        let jungle_back_style = r.u8()?;
        let hell_back_style = r.u8()?;
        let wind_speed_target = r.f32()?;
        let num_clouds = r.u8()?;
        let mut tree_x = [0i32; 3];
        for x in tree_x.iter_mut() {
            *x = r.i32()?;
        }
        let mut tree_style = [0u8; 4];
        for s in tree_style.iter_mut() {
            *s = r.u8()?;
        }
        let mut cave_back_x = [0i32; 3];
        for x in cave_back_x.iter_mut() {
            *x = r.i32()?;
        }
        let mut cave_back_style = [0u8; 4];
        for s in cave_back_style.iter_mut() {
            *s = r.u8()?;
        }
        let tree_tops: [u8; TREE_TOPS_BYTES] = r
            .take(TREE_TOPS_BYTES)?
            .try_into()
            .expect("take(TREE_TOPS_BYTES)");
        let max_raining = r.f32()?;
        let mut world_flags = [BitsByte::new(); 11];
        for b in world_flags.iter_mut() {
            *b = r.bitsbyte()?;
        }
        let sundial_cooldown = r.u8()?;
        let moondial_cooldown = r.u8()?;
        let mut saved_ore_tiers = [0i16; 7];
        for ore in saved_ore_tiers.iter_mut() {
            *ore = r.i16()?;
        }
        let invasion_type = r.i8()?;
        let lobby_id = r.u64()?;
        let sandstorm_severity = r.f32()?;
        let n = r.u8()? as usize;
        let mut extra_spawn_points = Vec::with_capacity(n);
        for _ in 0..n {
            extra_spawn_points.push((r.i16()?, r.i16()?));
        }
        let dungeon_x = r.i16()?;
        let dungeon_y = r.i16()?;
        Some(Self {
            time,
            day_time: flags.get(0),
            blood_moon: flags.get(1),
            eclipse: flags.get(2),
            moon_phase,
            max_tiles_x,
            max_tiles_y,
            spawn_tile_x,
            spawn_tile_y,
            world_surface,
            rock_layer,
            world_id,
            world_name,
            game_mode,
            unique_id,
            generator_version,
            moon_type,
            backgrounds,
            ice_back_style,
            jungle_back_style,
            hell_back_style,
            wind_speed_target,
            num_clouds,
            tree_x,
            tree_style,
            cave_back_x,
            cave_back_style,
            tree_tops,
            max_raining,
            world_flags,
            sundial_cooldown,
            moondial_cooldown,
            saved_ore_tiers,
            invasion_type,
            lobby_id,
            sandstorm_severity,
            extra_spawn_points,
            dungeon_x,
            dungeon_y,
        })
    }
}

/// `msg 8 SpawnRequest`'s body (`NetMessage.cs:417-421`): the requested spawn
/// tile and the team.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpawnRequest {
    pub x: i32,
    pub y: i32,
    pub team: u8,
}

/// `msg 12 PlayerSpawn`'s body (`NetMessage.cs:439-451`; the read side is
/// `MessageBuffer.cs:901-951`): the player id first, then where the player
/// spawned, the respawn timer, the death counters, the team and the spawn
/// context. The server forces the id to the sender (`MessageBuffer.cs:903-907`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerSpawn {
    /// `Player.whoAmI`; server-forced on read (`MessageBuffer.cs:903-907`).
    pub player_id: u8,
    pub x: i16,
    pub y: i16,
    pub respawn_timer: i32,
    pub deaths_pve: i16,
    pub deaths_pvp: i16,
    pub team: u8,
    /// `PlayerSpawnContext`, the low byte (`MessageBuffer.cs:919`).
    pub spawn_context: u8,
}

/// `msg 11 TileFrameSection`'s body (`NetMessage.cs:433-438`): the section
/// rectangle as four `(short)`s — `WorldGen.SectionTileFrame(sectionStartX,
/// sectionStartY, sectionEndXInclusive, sectionEndYInclusive)`
/// (`MessageBuffer.cs:942-947`, `WorldGen.cs:80343`). Deprecated on the wire
/// (`MessageID.cs:29-30`): no C# `SendData(11)` call site remains.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TileFrameSection {
    pub start_x: i16,
    pub start_y: i16,
    pub end_x: i16,
    pub end_y: i16,
}

/// `msg 31 RequestChestOpen`'s body (`NetMessage.cs:868-871`): the chest
/// tile's top-left. The server answers `33` + the whole `32`/`155` contents
/// (`MessageBuffer.cs:1868-1895`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChestOpenRequest {
    pub x: i16,
    pub y: i16,
}

/// `msg 32 SyncChestItem`'s body (`NetMessage.cs:872-886`): one chest slot's
/// item. `stack`/`prefix`/`kind` are the C#'s written order (`short stack`,
/// `byte prefix`, `short type` - the type is zeroed when the item has no
/// name, `:870-873`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChestItem {
    /// `Chest` index (`short`).
    pub chest: i16,
    /// `Chest.item[]` slot (`byte`).
    pub slot: u8,
    pub stack: i16,
    pub prefix: u8,
    pub kind: i16,
}

/// `msg 34 ChestUpdates`'s body (`NetMessage.cs:921-936`, S1-I-1 wave I):
/// the action byte (0/2/4 place chest/dresser/piggy-bank, 1/3/5 destroy —
/// the client send sites `Player.cs:53785-53796`), the tile, the style, and
/// the resulting chest index. The writer's last short is `number5` on the
/// server and a literal `0` on the client (`:918-927`); the host reader
/// zeroes it before its place/destroy pass (`MessageBuffer.cs:1991-1994`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChestUpdates {
    /// The C#'s `b4` action byte.
    pub action: u8,
    pub x: i16,
    pub y: i16,
    pub style: i16,
    /// `PlaceChest`'s return (`-1` = refused) or `Chest.FindChest`'s index
    /// on the destroy relays; the client's own send writes 0.
    pub chest: i16,
}

/// `msg 81 CombatTextInt`'s body (`NetMessage.cs:1192-1200`, S1-I-1 wave I):
/// two floats, `WriteRGB`'s three bytes and the `(int)` amount. The client
/// truncates the floats and spawns `CombatText.NewText` at
/// `Rectangle(x, y, 0, 0)` (`MessageBuffer.cs:3319-3326`); the one C# send
/// site is `NPC.HealEffect`'s broadcast (`NPC.cs:77440-77443`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CombatTextInt {
    pub x: f32,
    pub y: f32,
    pub color: Rgb,
    pub amount: i32,
}

/// `msg 33 SyncPlayerChest`'s body (`NetMessage.cs:887-920`): the chest index,
/// its tile position and the optional name (`name_len` = 1..=20 with the text
/// following, 0 = none, 255 = a too-long name the C# refuses,
/// `MessageBuffer.cs:2004-2012`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerChest {
    pub chest: i16,
    pub x: i16,
    pub y: i16,
    /// The C#'s `num24` byte: 0 none, 1..=20 a name follows, 255 refused.
    pub name_len: u8,
    pub name: String,
}

/// `msg 46 OpenSignRequest`'s body (`NetMessage.cs:984-987`): the sign tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SignRequest {
    pub x: i16,
    pub y: i16,
}

/// `msg 47 OpenSignResponse`'s body (`NetMessage.cs:988-995`): the sign index,
/// its tile position, the text and the two flag bytes (`number2` = the
/// sender's `whoAmI`, `number3` = a `BitsByte` whose bit 0 suppresses the
/// client's `OpenSign`, `MessageBuffer.cs:2400-2403`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignData {
    pub sign: i16,
    pub x: i16,
    pub y: i16,
    pub text: String,
    pub sender: u8,
    pub flags: u8,
}

/// `msg 50 PlayerBuffs`'s body (`NetMessage.cs:1005-1018`): the player id then
/// the live buff ids as `ushort`s, terminated by a zero. The reader gives
/// every listed buff a time of 60 ticks (`MessageBuffer.cs:2470-2471`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerBuffs {
    pub player_id: u8,
    pub buffs: Vec<u16>,
}

/// `msg 53 AddNPCBuff`'s body (`NetMessage.cs:1028-1032`): the NPC slot, the
/// buff id and its duration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AddNpcBuff {
    pub npc: i16,
    pub buff_type: u16,
    pub time: i16,
}

/// `msg 54 NPCBuffs`'s body (`NetMessage.cs:1033-1049`): the NPC slot then the
/// `(buff, time)` pairs as `ushort`s, terminated by a zero buff id
/// (`MessageBuffer.cs:2659-2674`). The C# writes into `NPC.buffType[20]`
/// (`NPC.cs:6205-6209`), so at most `NPC_MAX_BUFFS` pairs decode; a longer
/// run drops the frame rather than truncating it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NpcBuffs {
    pub npc: i16,
    pub buffs: Vec<(u16, u16)>,
}

/// `msg 59 HitSwitch`'s body (`NetMessage.cs:1073-1076`): the switch tile. The
/// receiver replays `Wiring.HitSwitch` on it (`MessageBuffer.cs:2682-2693`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HitSwitch {
    pub x: i16,
    pub y: i16,
}

/// `msg 19 ToggleDoorState`'s body (`NetMessage.cs:543-548` — W4-f11 seam
/// 8.2): the action byte, the tile and `number4 == 1f` → a direction byte
/// (1 = right/down). The reader maps 0/1 open/close door, 2/3 trapdoor
/// up/down, 4/5 tall gate open/close and relays with the normalised
/// direction (`MessageBuffer.cs:1299-1334`). KEEP-ONE-BY-UNION: g48's
/// `net.rs` carries the same struct — byte-identical, merge dedupe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DoorToggle {
    /// `b5` — 0 open, 1 close, 2/3 trapdoor, 4/5 tall gate.
    pub action: u8,
    pub x: i16,
    pub y: i16,
    /// `num47`: the reader reads `!= 0` → 1 else -1; the wire byte is 0/1.
    pub direction: u8,
}
// (`msg 35 PlayerHeal` / `msg 36 SyncPlayerZone` bodies are the W4-d96
// structs below — keep-one dedupe at the g48 merge; d96's zone words are
// `BitsByte`, d98's plain `u8` form encodes the identical seven bytes.)

/// `msg 80 SyncPlayerChestIndex`'s body (`NetMessage.cs:1188-1191`): which
/// chest a player has open (`-3..8000`, `MessageBuffer.cs:3216-3227`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerChestIndex {
    pub player_id: u8,
    pub chest: i16,
}

/// `msg 155 SyncChestSize`'s body (`NetMessage.cs:1686-1689`): the chest index
/// and its `maxItems` (`MessageBuffer.cs:4429-4438`'s `Chest.Resize`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChestSize {
    pub chest: i16,
    pub size: i16,
}

/// `msg 69 ChestName`'s body (`NetMessage.cs:1127-1134`): the chest index, its
/// tile and the new name - the `33` rename's relay
/// (`MessageBuffer.cs:3059-3078`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChestName {
    pub chest: i16,
    pub x: i16,
    pub y: i16,
    pub name: String,
}

// ---- S1-I-1 wave A: the join bundle's payload bodies ----

/// `msg 30 TogglePVP`'s body (`NetMessage.cs:864-867`): the player id then
/// `Player.hostile`. The server overrides the id to the sender
/// (`MessageBuffer.cs:1853-1857`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TogglePvp {
    pub player_id: u8,
    pub hostile: bool,
}

/// `msg 128 LandGolfBallInCup`'s body (`NetMessage.cs:1551-1557`, S1-I-1
/// W4-d93): `(byte)number` (the owner), `(ushort)number5`/`(ushort)number6`
/// (the cup's tile coords), `(ushort)number2` (the hit count, the ball's
/// `ai[1]`) and `(ushort)number3` (the ball's projectile type). The writer's
/// field order is NOT the argument order — the reader mirrors it
/// (`MessageBuffer.cs:4060-4064`: owner, x, y, hits, type).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GolfBallInCup {
    pub owner: u8,
    pub x: u16,
    pub y: u16,
    pub hits: u16,
    pub ball_type: u16,
}

/// `msg 109 MassWireOperation`'s body (`NetMessage.cs:1442-1448`, S1-I-1
/// W4-d93): the drag's start/end tile points as four `(short)`s, then the
/// `(byte)` tool mode — the `WiresUI.Settings.MultiToolMode` flags
/// (`WiresUI.cs:13-21`: Red 1 / Green 2 / Blue 4 / Yellow 8 / Actuator 0x10 /
/// Cutter 0x20). The reader runs the operation under a temporary ToolMode
/// swap and restores it (`MessageBuffer.cs:3781-3786`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MassWireOperation {
    pub start_x: i16,
    pub start_y: i16,
    pub end_x: i16,
    pub end_y: i16,
    pub tool_mode: u8,
}

/// `msg 110 MassWireOperationPay`'s body (`NetMessage.cs:1449-1453`, S1-I-1
/// W4-d93): `(short)number` (the item type — 530 Wire or 849 Actuator),
/// `(short)number2` (the consumed count) and `(byte)number3` (the billed
/// player). The client only pays when `number3 == Main.myPlayer`
/// (`MessageBuffer.cs:3797`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MassWireOperationPay {
    pub item_type: i16,
    pub count: i16,
    pub player: u8,
}

/// `msg 42 Unknown42`'s body (`NetMessage.cs:970-974`): the player id,
/// `statMana` and `statManaMax`, both `short` (`MessageBuffer.cs:2290-2306`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerMana {
    pub player_id: u8,
    pub mana: i16,
    pub max_mana: i16,
}

/// `msg 45 TeamChange`'s body (`NetMessage.cs:979-983`): the player id then
/// `Player.team` as a byte (`MessageBuffer.cs:2325-2336`). `157
/// TeamChangeFromUI` shares the case and the body byte-for-byte (the writer's
/// `case 45: case 157:` fall-through, `NetMessage.cs:979-980`) and adds the
/// host-side team-spawn tail (`MessageBuffer.cs:2355-2363` → `158`); its id +
/// codec landed with wave B (`id::TEAM_CHANGE_UI`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TeamChange {
    pub player_id: u8,
    pub team: u8,
}

/// `msg 60 Unknown60`'s body (`NetMessage.cs:1077-1082`): the NPC slot, its
/// `homeTileX`/`homeTileY` (`short`s) and the household status byte —
/// `WorldGen.TownManager.GetHouseholdStatus` (`NetMessage.cs:3004`; the
/// reader's arms: 1 = homeless/kick-out, 2 = room set,
/// `MessageBuffer.cs:2708-2737`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NpcHouse {
    pub npc: i16,
    pub home_x: i16,
    pub home_y: i16,
    pub status: u8,
}

/// `msg 56 UniqueTownNPCInfoSyncRequest`'s body (`NetMessage.cs:1055-1063`):
/// `(short)` npc slot, then — ONLY in the host's answer (`netMode == 2`) —
/// `GivenName` (`BinaryWriter.Write(string)`: 7-bit length + UTF-8) and
/// `(int)` townNpcVariationIndex. The client's request is the bare slot
/// (`NPC.cs:90564`); the host's read arm answers it back to the asker
/// (`MessageBuffer.cs:2626`), the client's read arm stores the pair behind
/// the `0..Main.maxNPCs` slot gate (`:2615-2623`). W4-g49 (from W4-d92).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UniqueTownNpcInfo {
    pub npc: i16,
    /// Present only in the host's answer (`NetMessage.cs:1057` netMode gate).
    pub info: Option<(String, i32)>,
}

/// `msg 61 SpawnBossInvader`'s body (`NetMessage.cs:1083-1086`): two shorts -
/// the player to spawn on and the event selector. Positive selectors are
/// `NPCID` boss types gated by `NPCID.Sets.MPAllowedEnemies`
/// (`MessageBuffer.cs:2748-2753`); negatives are the event ladder. Client→
/// server only — every send site is a `netMode == 1` arm; the host answers
/// with `7`/`78` pushes. W4-g49 (from W4-d99).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpawnBossEvent {
    pub player: i16,
    pub event: i16,
}

/// `msg 63/64 SyncTilePaintOrCoating / SyncWallPaintOrCoating`'s shared body
/// (`NetMessage.cs:1091-1097`): the tile, the paint id byte and the coat flag
/// byte — `coat == 0` paints (`WorldGen.paintTile`/`paintWall`), anything
/// else coats (`paintCoatTile`/`paintCoatWall`,
/// `MessageBuffer.cs:2909-2948`), then the host relays. W4-g49 (from W4-d90).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TilePaint {
    pub x: i16,
    pub y: i16,
    pub paint: u8,
    /// `b12`/`b10`: 0 = paint, non-zero = illuminant coat.
    pub coat: u8,
}

/// `msg 65 TeleportEntity`'s body (`NetMessage.cs:1098-1119`): a BitsByte
/// (bit 0/1 = the kind's low two bits, bit 2 = "take the position from the
/// player", bit 3 = the extraInfo int follows), `(short)` entity slot, the
/// destination floats, `(byte)` teleport style, then the optional
/// `(int)` extraInfo (the portal color for style 4). Kinds: 0 player
/// teleport, 1 NPC teleport (host, style != 4), 2 player-to-player, 3 the
/// client's ack. The host forces the entity to the sender
/// (`MessageBuffer.cs:3035-3038`), overrides the position from the live player
/// when bit 2 is set (`:3061-3064`). Both directions. The C# writes bit 3 only
/// when `number7 != 0` (`NetMessage.cs:1104`, `:1110-1113`): senders pass
/// `None` for 0. W4-g49 (from W4-d99).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TeleportEntity {
    pub entity: i16,
    pub x: f32,
    pub y: f32,
    pub style: u8,
    /// 0 player, 1 NPC, 2 player-to-player, 3 ack.
    pub kind: u8,
    pub get_pos_from_player: bool,
    pub extra_info: Option<i32>,
}

impl TeleportEntity {
    fn flags(&self) -> BitsByte {
        let mut b = BitsByte::new();
        b.set(0, self.kind & 1 == 1);
        b.set(1, self.kind & 2 == 2);
        b.set(2, self.get_pos_from_player);
        b.set(3, self.extra_info.is_some_and(|v| v != 0));
        b
    }
}

/// `msg 66 Unknown66`'s body (`NetMessage.cs:1120-1123`): the player id then
/// the heal amount as a `short`. Sent by the Moon Leech Clot's contact arm
/// (`Projectile.cs:28513-28524`); the host applies the same clamp and relays
/// (`MessageBuffer.cs:3036-3055`, the `num71 > 0` gate lives in the apply arm,
/// not the codec). W4-g49 (from W4-d94).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HealPlayer {
    pub player_id: u8,
    pub heal: i16,
}

/// `msg 68 Unknown68`'s body (`NetMessage.cs:1124-1126`): one
/// `BinaryWriter.Write(string)` — `Main.clientUUID`, the client's
/// `Guid.NewGuid().ToString()` (`Main.cs:10906`). Sent in the `3 PlayerId`
/// join push right after `4 SyncPlayer` (`MessageBuffer.cs:248-249`); the
/// host's arm reads the string and drops it (`:3056-3058`). The id is
/// gate-whitelisted pre-spawn (`MessageBuffer.cs:165`). W4-g49 (from W4-d95).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClientUuid {
    pub uuid: String,
}

/// `msg 73 RequestTeleport`'s body (`NetMessage.cs:1152-1154`): one byte —
/// the teleport item kind: 0 teleportation potion, 1 magic conch
/// (`Player.cs:43029`), 2 demon conch (`:43062`), 3 shellphone home
/// (`:43103`), 4 no-space fallback (`:6069`). The host runs the matching
/// `Player` method on the sender (`MessageBuffer.cs:3127-3146`), which
/// answers with a `65`. Client→server only. W4-g49 (from W4-d99).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RequestTeleport {
    pub kind: u8,
}

/// `msg 77 TemporaryAnimation`'s body (`NetMessage.cs:1167-1172`):
/// `(short)` animationType, `(ushort)` tileType, `(short)` x, `(short)` y —
/// `Animation.NewTemporaryAnimation`'s four args verbatim
/// (`MessageBuffer.cs:3183-3185`). Sent only by the host's
/// `SendTemporaryAnimation` (`NetMessage.cs:2738-2744`, `netMode == 2`) to
/// one client; server→client only. W4-g49 (from W4-d99).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TemporaryAnimation {
    pub animation_type: i16,
    pub tile_type: u16,
    pub x: i16,
    pub y: i16,
}

/// `msg 78 ReportInvasionProgress`'s body (`NetMessage.cs:1173-1178`):
/// `(int)` progress, `(int)` progressMax, `(sbyte)` icon, `(sbyte)` wave —
/// `Main.ReportInvasionProgress`'s four args verbatim
/// (`MessageBuffer.cs:3186-3191`, client-only read). Server→client only.
/// W4-g49 (from W4-d99).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvasionProgress {
    pub progress: i32,
    pub progress_max: i32,
    pub icon: i8,
    pub wave: i8,
}

// ---- W4-g49 F21-TAIL: the transplanted bodies (byte-verbatim from
// origin/task/W4-f21-net-ids-verify-tail 5274a097) ----

/// `msg 48 LiquidUpdate`'s body (`NetMessage.cs:996-1004`): the tile as two
/// `(short)`s, `tile.liquid` byte and `tile.liquidType()` byte. The reader
/// (`MessageBuffer.cs:2407-2446`) applies both, runs the host spam check
/// (`:2413-2427`, the ±10-tile window around the sender's centre) and
/// re-frames; a drained tile (`b2 == 0`) is re-pushed as `48` (`:2441`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LiquidUpdate {
    pub x: i16,
    pub y: i16,
    pub liquid: u8,
    /// `Tile.liquidType()` (`Tile.cs:235`): 0 water, 1 lava, 2 honey,
    /// 3 shimmer.
    pub liquid_type: u8,
}

/// `msg 52 LockAndUnlock`'s body (`NetMessage.cs:1023-1027`): the action
/// byte (`number2`), the tile as two `(short)`s (`number3`/`number4`). The
/// reader (`MessageBuffer.cs:2531-2564`) maps 1 chest-unlock, 2 door-unlock,
/// 3 chest-lock; any other kind is a silent no-op. The host relays with
/// `number = 0` (`:2541`/`:2550`/`:2559`) — the player id never rides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LockAndUnlock {
    /// 1 = `Chest.Unlock`, 2 = `WorldGen.UnlockDoor`, 3 = `Chest.Lock`.
    pub action: u8,
    pub x: i16,
    pub y: i16,
}

/// `msg 57 Unknown57`'s body (`NetMessage.cs:1064-1068`): the three
/// world-evil bytes `WorldGen.tGood`, `tEvil`, `tBlood` in that order
/// (writer order good→evil→blood; the reader assigns the same order,
/// `MessageBuffer.cs:2634-2636`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorldEvilBytes {
    pub good: u8,
    pub evil: u8,
    pub blood: u8,
}

/// `msg 58 InstrumentSound`'s body (`NetMessage.cs:1069-1072`): the player
/// id byte then the pitch float (`number2`, the raw `writer.Write(number2)`
/// — no cast). The reader (`MessageBuffer.cs:2639-2681`) forces the id to
/// the sender on the host and relays; the client's switch plays the guitar
/// chords (4057/4372/4715), drums (4673) or the item sound (507 → Item35,
/// 1305 → Item47, else Item26) with `Main.musicPitch = pitch`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InstrumentSound {
    pub player_id: u8,
    pub pitch: f32,
}

/// `msg 76 QuestsCountSync`'s body (`NetMessage.cs:1162-1166`): the player
/// id byte, `anglerQuestsFinished` int, `golferScoreAccumulated` int. The
/// reader (`MessageBuffer.cs:3164-3182`) skips its own echo unless
/// `ServerSideCharacter`, forces the id to the sender on the host and
/// relays to the others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuestsCountSync {
    pub player_id: u8,
    pub angler_quests_finished: i32,
    pub golfer_score: i32,
}

/// `msg 79 PlaceObject`'s body (`NetMessage.cs:1179-1187`): the tile as two
/// `(short)`s, the object `(short)` type, the `(short)` style, the
/// `(byte)` alternative, the `(sbyte)` random and `number7 == 1` as a bool
/// (the reader maps it back to `direction = 1 : -1`,
/// `MessageBuffer.cs:3200`). The host gates on `InWorld(x, y, 10)` + the
/// section having been sent (`:3204`) before `WorldGen.PlaceObject`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlaceObject {
    pub x: i16,
    pub y: i16,
    pub kind: i16,
    pub style: i16,
    pub alternative: u8,
    pub random: i8,
    /// The writer's `number7 == 1` bool; the reader's `direction` is
    /// `1` when true, `-1` when false.
    pub direction: bool,
}

/// `msg 72 TravelMerchantItems`'s body (`NetMessage.cs:1144-1151`): the
/// `Main.travelShop` array — `Main.TravelShopMaxSlots = 40` (`Main.cs:67029`)
/// `short` item types (`MessageBuffer.cs:3118-3126`). The wire is a fixed
/// 40-entry array: the encoder writes exactly `TRAVEL_SHOP_MAX_SLOTS`
/// shorts and pads a shorter `items` vector with zeros (AUDIT 18/a18-215).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TravelShop {
    pub items: Vec<i16>,
}

/// `Main.TravelShopMaxSlots` (`Main.cs:67029`).
pub const TRAVEL_SHOP_MAX_SLOTS: usize = 40;

/// `msg 74 AnglerQuest`'s body (`NetMessage.cs:1155-1161`): `Main.anglerQuest`
/// as a byte and whether the recipient's name is in
/// `Main.anglerWhoFinishedToday` (`MessageBuffer.cs:3147-3153` sets
/// `anglerQuestFinished`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AnglerQuest {
    pub quest: u8,
    pub finished: bool,
}

/// `msg 126 SyncRevengeMarker`'s body — `RevengeMarker.WriteSelfTo`
/// (`CoinLossRevengeSystem.cs:299-310`), read field-for-field by
/// `AddMarkerFromReader` (`:335`). Sent by `SendCoinLossRevengeMarker`
/// (`NetMessage.cs:2770`); the join push is `SendAllMarkersToPlayer`
/// (`CoinLossRevengeSystem.cs:522`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RevengeMarker {
    pub unique_id: i32,
    pub x: f32,
    pub y: f32,
    pub npc_net_id: i32,
    pub npc_hp_percent: f32,
    pub npc_type: i32,
    pub npc_ai_style: i32,
    pub coins_value: i32,
    pub base_value: f32,
    pub spawned_from_statue: bool,
}

// ---- W4-d97 (S1-I-1 player-family SECOND half): the high-region bodies ----
// Bodies + codecs only; the dispatcher apply/relay arms stay parked (S1-I-4).

/// `PlayerDeathReason` (`DataStructures/PlayerDeathReason.cs`), the shared
/// reason block of `117 PlayerHurtV2` / `118 PlayerDeathV2`
/// (`NetMessage.cs:1471`/`:1479` write it via `_currentPlayerDeathReason`,
/// set by `SendPlayerHurt`/`SendPlayerDeath`, `:2746`/`:2756`). The indices
/// default to -1 and the type/prefix fields to 0 (`:8-20`); the wire is the
/// flag byte then the present fields in bit order (`WriteSelfTo`,
/// `:138-182`; `FromReader`, `:184-221`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerDeathReason {
    /// bit 0 — `(short)` when != -1 (`PlayerDeathReason.cs:141`/`:150-153`).
    pub source_player_index: i16,
    /// bit 1 — `(short)` when != -1 (`:142`/`:154-157`).
    pub source_npc_index: i16,
    /// bit 2 — `(short)` when != -1 (`:143`/`:158-161`).
    pub source_projectile_local_index: i16,
    /// bit 3 — `(byte)` when != -1 (`:144`/`:162-165`). The C# casts the int
    /// to a byte, so -1 would ride as 255; the port keeps the flag test on
    /// the un-cast value (`LegacyDefault`'s 255 is a *present* other-index).
    pub source_other_index: i16,
    /// bit 4 — `(short)` when != 0 (`:145`/`:166-169`).
    pub source_projectile_type: i16,
    /// bit 5 — `(short)` when != 0 (`:146`/`:170-173`).
    pub source_item_type: i16,
    /// bit 6 — `(byte)` when != 0 (`:147`/`:174-177`).
    pub source_item_prefix: u8,
    /// bit 7 — the string when present (`:148`/`:178-181`). The port's wire
    /// strings are literal-mode `BinaryWriter.Write(string)`
    /// (a 7-bit length + UTF-8), same as every other body here.
    pub source_custom_reason: Option<String>,
}

impl Default for PlayerDeathReason {
    /// The C# field initialisers (`PlayerDeathReason.cs:8-22`): -1 indices,
    /// 0 types, no custom reason.
    fn default() -> Self {
        Self {
            source_player_index: -1,
            source_npc_index: -1,
            source_projectile_local_index: -1,
            source_other_index: -1,
            source_projectile_type: 0,
            source_item_type: 0,
            source_item_prefix: 0,
            source_custom_reason: None,
        }
    }
}

impl PlayerDeathReason {
    /// `PlayerDeathReason.ByOther(type)` (`PlayerDeathReason.cs:105-111`).
    pub fn by_other(kind: i16) -> Self {
        Self { source_other_index: kind, ..Self::default() }
    }

    /// `PlayerDeathReason.ByNPC(index)` (`PlayerDeathReason.cs:79-85`).
    pub fn by_npc(index: i16) -> Self {
        Self { source_npc_index: index, ..Self::default() }
    }

    /// `PlayerDeathReason.ByPlayer(index)` (`PlayerDeathReason.cs:95-103`).
    pub fn by_player(index: i16) -> Self {
        Self { source_player_index: index, ..Self::default() }
    }

    /// `PlayerDeathReason.ByProjectile(playerIndex, projectileIndex)`
    /// (`PlayerDeathReason.cs:113-127`): the local projectile index is the
    /// port's slot stand-in (`>= 0` marks it present for `GetDeathText`).
    pub fn by_projectile(player_index: i16, projectile_local: i16, projectile_type: i16) -> Self {
        Self {
            source_player_index: player_index,
            source_projectile_local_index: projectile_local,
            source_projectile_type: projectile_type,
            ..Self::default()
        }
    }

    /// `WriteSelfTo` (`PlayerDeathReason.cs:138-182`): the flag byte then the
    /// present fields in bit order.
    pub fn write_to(&self, w: NetWriter) -> NetWriter {
        let mut b = BitsByte::new();
        b.set(0, self.source_player_index != -1);
        b.set(1, self.source_npc_index != -1);
        b.set(2, self.source_projectile_local_index != -1);
        b.set(3, self.source_other_index != -1);
        b.set(4, self.source_projectile_type != 0);
        b.set(5, self.source_item_type != 0);
        b.set(6, self.source_item_prefix != 0);
        b.set(7, self.source_custom_reason.is_some());
        let mut w = w.bitsbyte(b);
        if b.get(0) {
            w = w.i16(self.source_player_index);
        }
        if b.get(1) {
            w = w.i16(self.source_npc_index);
        }
        if b.get(2) {
            w = w.i16(self.source_projectile_local_index);
        }
        if b.get(3) {
            w = w.u8(self.source_other_index as u8);
        }
        if b.get(4) {
            w = w.i16(self.source_projectile_type);
        }
        if b.get(5) {
            w = w.i16(self.source_item_type);
        }
        if b.get(6) {
            w = w.u8(self.source_item_prefix);
        }
        if let Some(reason) = &self.source_custom_reason {
            w = w.str(reason);
        }
        w
    }

    /// `FromReader` (`PlayerDeathReason.cs:184-221`): absent fields keep the
    /// constructor defaults (-1 / 0 / null).
    pub fn read_from(r: &mut NetReader) -> Option<Self> {
        let b = r.bitsbyte()?;
        Some(Self {
            source_player_index: if b.get(0) { r.i16()? } else { -1 },
            source_npc_index: if b.get(1) { r.i16()? } else { -1 },
            source_projectile_local_index: if b.get(2) { r.i16()? } else { -1 },
            // The wire byte widens back to the int field; an absent flag
            // keeps -1, a present 255 stays 255 (`LegacyDefault`).
            source_other_index: if b.get(3) { r.u8()? as i16 } else { -1 },
            source_projectile_type: if b.get(4) { r.i16()? } else { 0 },
            source_item_type: if b.get(5) { r.i16()? } else { 0 },
            source_item_prefix: if b.get(6) { r.u8()? } else { 0 },
            source_custom_reason: if b.get(7) { Some(r.str()?) } else { None },
        })
    }
}


/// `msg 140 SetMiscEventValues`'s body (`NetMessage.cs:1627-1630`): a kind
/// byte then an `int`. Kind 0 is the credits roll's remaining frames
/// (`CreditsRollEvent.cs:27-33`, S2c); kinds 1/2 are the client's town-slime
/// transform requests (`NPC.cs:19164`/`:19140`, C2s) — the host applies
/// (`MessageBuffer.cs:4250-4260`). Both directions since W4-g51 id-140.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MiscEventValue {
    pub kind: u8,
    pub value: i32,
}

/// `TrackedProjectileReference.Write/Read`
/// (`DataStructures/TrackedProjectileReference.cs:22-26`, `:33-37`): the
/// projectile key as an `int` then the type as a `short`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TrackedProjectileRef {
    pub key: i32,
    pub kind: i16,
}

/// `msg 142 SyncProjectileTrackers`'s body (`NetMessage.cs:1639-1646`): the
/// player id, then `piggyBankProjTracker` and `voidLensChest`
/// (`Player.cs:2872-2874`), each one `TrackedProjectileReference`
/// (`MessageBuffer.cs:4282-4297`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProjectileTrackers {
    pub player_id: u8,
    pub piggy_bank: TrackedProjectileRef,
    pub void_lens: TrackedProjectileRef,
}

/// `msg 147 SyncLoadout`'s body (`NetMessage.cs:1660-1664`): the player id,
/// the `CurrentLoadoutIndex` byte, then `hideVisibleAccessory` packed into one
/// `ushort` by `WriteAccessoryVisibility` (`NetMessage.cs:1987-1998` — bit `i`
/// per slot, `Player.cs:1708`'s `bool[10]`); the reader unpacks it
/// (`MessageBuffer.cs:4654-4661`) after `TrySwitchingLoadout` (`:4442`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SyncLoadout {
    pub player_id: u8,
    pub loadout: u8,
    pub hide_accessory: u16,
}

// ---- S1-I-1 wave E: the event/misc tail bodies (W4-d99) ----








// ---- S1-I-1 wave D94: the projectile family's support bodies (2nd half) ----


/// `msg 99 MinionRestTargetUpdate`'s body (`NetMessage.cs:1383-1386`): the
/// player id then `Player.MinionRestTargetPoint` as a `Vector2` (two `float`s,
/// `Player.cs:3006`). Sent when the local point drifts from the last-synced
/// copy (`Main.cs:17678-17681`); the server overrides the id to the sender
/// and relays (`MessageBuffer.cs:3570-3583`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MinionRestTarget {
    pub player_id: u8,
    pub x: f32,
    pub y: f32,
}

/// `msg 115 MinionAttackTargetUpdate`'s body (`NetMessage.cs:1387-1390`): the
/// player id then `Player.MinionAttackTargetNPC` as a `short`
/// (`Player.cs:3008`, `-1` = none). Sent on change (`Main.cs:17682-17685`);
/// the server overrides the id and relays (`MessageBuffer.cs:3584-3597`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MinionAttackTarget {
    pub player_id: u8,
    pub npc: i16,
}

// ---- S1-I-1 wave B: the world-sync region's payload bodies ----

/// `msg 17 TileManipulation`'s body (`NetMessage.cs:530-536`): the edit kind
/// byte, the tile as two `short`s, the `short` payload and a `byte` style.
/// The reader (`MessageBuffer.cs:1119-1288`) dispatches kinds 0-23
/// (KillTile/PlaceTile/KillWall/PlaceWall/wires/slope/actuator/gates/replace,
/// `:1157-1275`); the host counts spam (`:1141-1146`), forces `fail` when the
/// section was never sent (`:1148-1151`) and relays as `17` — or a
/// `SendTileSquare(-1, x, y, 5)` when the placement survived (`:1281`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TileEdit {
    /// `b13` — the edit kind (`MessageBuffer.cs:1157-1275`).
    pub kind: u8,
    pub x: i16,
    pub y: i16,
    /// `num152` — the tile/wall type or the slope id; kind 14's slope.
    pub value: i16,
    /// `num153` — `PlaceTile`'s style (`MessageBuffer.cs:1173`).
    pub style: u8,
}

// `msg 11 TileFrameSection`'s body is the W4-d89 struct above (keep-one
// dedupe at the g48 merge — d89/d90 both landed it, byte-identical).


/// `msg 125 SyncTilePicking`'s body (`NetMessage.cs:1539-1544`): the player
/// id (host-overridden to the sender), the picked tile and the pick damage
/// byte (`Player.GetOtherPlayersPickTile`, `Player.cs:53751`; the host
/// relays to the others, `MessageBuffer.cs:4023-4042`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TilePicking {
    pub player_id: u8,
    pub x: i16,
    pub y: i16,
    pub damage: u8,
}

// ---- W4-d96 (S1-I-1 player-family first half): the low-region bodies ----
// Bodies + codecs only; the dispatcher apply/relay arms stay parked (S1-I-4).

/// `msg 35 PlayerHeal`'s body (`NetMessage.cs:937-940`): the player id then
/// the heal amount as a `short`. The server forces the id to the sender
/// (`MessageBuffer.cs:2162-2166`); the read side raises `HealEffect` for a
/// peer (`:2168-2171`) and relays (`:2172-2175`). The send site is
/// `Player.HealEffect` (`Player.cs:4522-4529`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerHeal {
    pub player_id: u8,
    pub amount: i16,
}

/// `msg 117 PlayerHurtV2`'s body (`NetMessage.cs:1469-1476`): `(byte)number`,
/// the death reason, `(short)number2` damage, `(byte)(number3 + 1f)`
/// direction, `(byte)number4` the `BitsByte{bit0 critical, bit1 pvp,
/// bit2 dodgeable}` packed by `SendPlayerHurt` (`:2749-2753`), `(sbyte)number5`
/// the immunity-cooldown counter. The reader subtracts the 1 back off the
/// direction and unpacks all three bits (`MessageBuffer.cs:3974-3982`), then
/// feeds `dodgeable` into `Player.Hurt` and back into the relay
/// (`:3881-3883`). AUDIT a14-g06-2 / a14-g08-7.
#[derive(Clone, Debug, PartialEq)]
pub struct PlayerHurtV2 {
    pub player_id: u8,
    pub reason: PlayerDeathReason,
    pub damage: i16,
    /// The wire value is `hitDirection + 1` (`NetMessage.cs:1473`); -1 rides
    /// as 0, +1 as 2. The reader is `int num38 = reader.ReadByte() - 1`
    /// (`MessageBuffer.cs:3976`) — a full-width int (-1..=254), not an `i8`
    /// wrap, so a byte >= 129 keeps its value (200 → 199). AUDIT 18/a18-206.
    pub hit_direction: i16,
    pub crit: bool,
    pub pvp: bool,
    /// The `dodgeable` argument of `SendPlayerHurt` (bit 2; `true` by
    /// default in the C# signature, `NetMessage.cs:2746-2752`) — the peer's
    /// `Player.Hurt` gates its dodge roll on it (`Player.cs:38566`).
    pub dodgeable: bool,
    /// `Player.Hurt`'s `cooldownCounter` (`ImmunityCooldownID`), an `sbyte`
    /// on the wire (`NetMessage.cs:1475`, `MessageBuffer.cs:3981`).
    pub cooldown_counter: i8,
}

impl PlayerHurtV2 {
    fn write_to(&self, w: NetWriter) -> NetWriter {
        let mut b = BitsByte::new();
        b.set(0, self.crit);
        b.set(1, self.pvp);
        b.set(2, self.dodgeable);
        let w = w.u8(self.player_id);
        let w = self.reason.write_to(w);
        w.i16(self.damage)
            .u8(self.hit_direction.wrapping_add(1) as u8)
            .bitsbyte(b)
            .i8(self.cooldown_counter)
    }

    fn read_from(r: &mut NetReader) -> Option<Self> {
        let player_id = r.u8()?;
        let reason = PlayerDeathReason::read_from(r)?;
        let damage = r.i16()?;
        let hit_direction = (r.u8()? as i16) - 1;
        let b = r.bitsbyte()?;
        let cooldown_counter = r.i8()?;
        Some(Self {
            player_id,
            reason,
            damage,
            hit_direction,
            crit: b.get(0),
            pvp: b.get(1),
            dodgeable: b.get(2),
            cooldown_counter,
        })
    }
}

/// `msg 118 PlayerDeathV2`'s body (`NetMessage.cs:1477-1483`):
/// `(byte)number`, the death reason, `(short)number2` damage,
/// `(byte)(number3 + 1f)` direction, `(byte)number4` the
/// `BitsByte{bit0 pvp}` packed by `SendPlayerDeath` (`:2756-2764`).
/// Unlike 117 there is no crit bit and no trailing cooldown sbyte. The
/// reader subtracts the 1 back off the direction and unpacks bit0 as pvp
/// (`MessageBuffer.cs:3990-4000`) before `Player.KillMe` (`:4001`).
#[derive(Clone, Debug, PartialEq)]
pub struct PlayerDeathV2 {
    pub player_id: u8,
    pub reason: PlayerDeathReason,
    pub damage: i16,
    /// The wire value is `hitDirection + 1` (`NetMessage.cs:1481`); -1 rides
    /// as 0, +1 as 2. The reader is `int num29 = reader.ReadByte() - 1`
    /// (`MessageBuffer.cs:3999`) — a full-width int (-1..=254), not an `i8`
    /// wrap (AUDIT 18/a18-206).
    pub hit_direction: i16,
    pub pvp: bool,
}

impl PlayerDeathV2 {
    fn write_to(&self, w: NetWriter) -> NetWriter {
        let mut b = BitsByte::new();
        b.set(0, self.pvp);
        let w = w.u8(self.player_id);
        let w = self.reason.write_to(w);
        w.i16(self.damage)
            .u8(self.hit_direction.wrapping_add(1) as u8)
            .bitsbyte(b)
    }

    fn read_from(r: &mut NetReader) -> Option<Self> {
        let player_id = r.u8()?;
        let reason = PlayerDeathReason::read_from(r)?;
        let damage = r.i16()?;
        let hit_direction = (r.u8()? as i16) - 1;
        let b = r.bitsbyte()?;
        Some(Self {
            player_id,
            reason,
            damage,
            hit_direction,
            pvp: b.get(0),
        })
    }
}

/// `msg 120 Emoji`'s body (`NetMessage.cs:1484-1487`): `(byte)number` the
/// player, `(byte)number2` the emote id. The host validates the id against
/// `EmoteID.Count` = 151 (`UI/EmoteID.cs:317`) before `EmoteBubble.NewBubble`
/// with the 360-tick lifetime (`MessageBuffer.cs:3912-3916`); the codec
/// keeps the byte verbatim either way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Emoji {
    pub player_id: u8,
    pub emote_id: u8,
}

/// `msg 134 UpdatePlayerLuckFactors`'s body (`NetMessage.cs:1588-1601`):
/// `(byte)number`, then the eight `Player` luck fields in writer order —
/// `ladyBugLuckTimeLeft` (int, `Player.cs:3084`), `torchLuck` (float,
/// `:3062`), `luckPotion` (byte, `:1134`), `HasGardenGnomeNearby` (bool,
/// `:2076`), `brokenMirrorBadLuck` (bool, `:2078`),
/// `equipmentBasedLuckBonus` (float, `:2774`), `coinLuck` (float, `:3092`),
/// `kiteLuckLevel` (byte, `:3094`). The reader mirrors the order
/// (`MessageBuffer.cs:4272-4280`) and applies + `RecalculateLuck` (`:4188`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UpdatePlayerLuckFactors {
    pub player_id: u8,
    pub ladybug_luck_time_left: i32,
    pub torch_luck: f32,
    pub luck_potion: u8,
    pub has_garden_gnome_nearby: bool,
    pub broken_mirror_bad_luck: bool,
    pub equipment_based_luck_bonus: f32,
    pub coin_luck: f32,
    pub kite_luck_level: u8,
}

impl UpdatePlayerLuckFactors {
    fn write_to(&self, w: NetWriter) -> NetWriter {
        w.u8(self.player_id)
            .i32(self.ladybug_luck_time_left)
            .f32(self.torch_luck)
            .u8(self.luck_potion)
            .bool(self.has_garden_gnome_nearby)
            .bool(self.broken_mirror_bad_luck)
            .f32(self.equipment_based_luck_bonus)
            .f32(self.coin_luck)
            .u8(self.kite_luck_level)
    }

    fn read_from(r: &mut NetReader) -> Option<Self> {
        Some(Self {
            player_id: r.u8()?,
            ladybug_luck_time_left: r.i32()?,
            torch_luck: r.f32()?,
            luck_potion: r.u8()?,
            has_garden_gnome_nearby: r.bool()?,
            broken_mirror_bad_luck: r.bool()?,
            equipment_based_luck_bonus: r.f32()?,
            coin_luck: r.f32()?,
            kite_luck_level: r.u8()?,
        })
    }
}

/// `msg 150 SpectatePlayer`'s body (`NetMessage.cs:1675-1678`):
/// `(byte)number` the spectating player, `(short)number2` the target —
/// -1 stops spectating (`MessageBuffer.cs:4372-4378`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpectatePlayer {
    pub player_id: u8,
    pub target: i16,
}

// ---- S1-I-1 wave B (W4-d92): the NPC family's second half ----

/// `msg 130 FishOutNPC`'s body (`NetMessage.cs:1558-1562`): `(ushort)` tile
/// x, `(ushort)` tile y, `(short)` npc type. The host multiplies both
/// coordinates by 16 and `NPC.NewNPC`s the type (`MessageBuffer.cs:4104-4110`);
/// type 682 (Red Slime) also flips `NPC.unlockedSlimeRedSpawn` once and
/// re-pushes `7 WorldData` (`:4095-4103`). The wire carries TILE coordinates
/// — the sender already divided by 16 (`Player.cs:52425`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FishOutNpc {
    pub tile_x: u16,
    pub tile_y: u16,
    pub npc_type: i16,
}

/// `msg 131 TamperWithNPC`'s body (`NetMessage.cs:1563-1574`): `(ushort)` npc
/// slot, `(byte)` kind; kind 1 appends `(int)` immune time + `(short)`
/// fromWho. The client's kind-1 arm calls `GetImmuneTime(time, fromWho)`
/// (`MessageBuffer.cs:4128-4131`); a slot ≥ `Main.maxNPCs` tames a throwaway
/// `new NPC()` instead (`:4127`). The only send site is the 485 statue-break
/// 582 spawn's `GetImmuneTime(-1, 20)` (`WorldGen.cs:48373-48376`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TamperWithNpc {
    pub npc: u16,
    pub kind: u8,
    /// Present only when `kind == 1` (the `(int)` time + `(short)` fromWho).
    pub immune: Option<(i32, i16)>,
}

/// `msg 136 SyncCavernMonsterType`'s body (`NetMessage.cs:1605-1615`): the
/// 2×3 `NPC.cavernMonsterType` grid (`NPC.cs:6585`, allocated `new int[2, 3]`
/// at `:95268`) written row-major as six `(ushort)`s — outer loop `i < 2`,
/// inner `j < 3`. The client stores them verbatim (`MessageBuffer.cs:4210-4216`);
/// the join push is `MessageBuffer.cs:870`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CavernMonsterTypes {
    /// `[i][j]`, row-major — the C#'s `int[2, 3]` narrowed to the wire's
    /// `ushort` (the values are npc types, `NPC.cs:18123-18129`).
    pub types: [[u16; 3]; 2],
}

/// `msg 40 SyncTalkNPC`'s body (`NetMessage.cs:960-963`): the player id then
/// `Player.talkNPC` as a `short` (`-1` = not talking). The server forces the
/// id to the sender (`MessageBuffer.cs:2258-2262`), applies `SetTalkNPC`
/// (`Player.cs:4375`) and relays (`:2265-2268`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TalkNpc {
    pub player_id: u8,
    pub npc: i16,
}

/// `msg 101 UpdateTowerShieldStrengths`'s body (`NetMessage.cs:1401-1406`):
/// the four `NPC.ShieldStrengthTower*` statics as `ushort`s in the written
/// order Solar, Vortex, Nebula, Stardust. Sent by the 629 bolt's shield chip
/// (`Projectile.cs:72944-72978`), the apocalypse start (`WorldGen.cs:86689`)
/// and the join push (`MessageBuffer.cs:869`). The reader clamps each to
/// `0..LunarShieldPowerMax` (= 100, `NPC.cs:95252`) — that clamp is the apply
/// arm's job (`MessageBuffer.cs:3611-3651`, parked for S1-I-4); the codec
/// carries the raw ushorts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TowerShields {
    pub solar: u16,
    pub vortex: u16,
    pub nebula: u16,
    pub stardust: u16,
}

/// `HalfTypeHelper.Convert(float)` — the FNA/XNA float32→float16 pack
/// (FNA `src/Graphics/PackedVector/HalfTypeHelper.cs`, the code Terraria's
/// `HalfVector2` rides; not in the decompiled trees, which stop at the game
/// assemblies). Verbatim: the round-to-nearest-even mantissa adds and the
/// subnormal/overflow arms, sign in bit 15.
pub fn half_pack(f: f32) -> u16 {
    let i = f.to_bits() as i32;
    let s = (i >> 16) & 0x0000_8000;
    let mut e = ((i >> 23) & 0x0000_00ff) - (127 - 15);
    let mut m = i & 0x007f_ffff;
    if e <= 0 {
        if e < -10 {
            return s as u16;
        }
        m |= 0x0080_0000;
        let t = 14 - e;
        let a = (1 << (t - 1)) - 1;
        let b = (m >> t) & 1;
        m = (m + a + b) >> t;
        (s | m) as u16
    } else if e == 0xff - (127 - 15) {
        if m == 0 {
            (s | 0x7c00) as u16
        } else {
            m >>= 13;
            (s | 0x7c00 | m | if m == 0 { 1 } else { 0 }) as u16
        }
    } else {
        m += 0x0000_0fff + ((m >> 13) & 1);
        if (m & 0x0080_0000) != 0 {
            m = 0;
            e += 1;
        }
        if e > 30 {
            return (s | 0x7c00) as u16;
        }
        (s | (e << 10) | (m >> 13)) as u16
    }
}

/// `HalfTypeHelper.Convert(ushort)` — the float16→float32 expand, verbatim
/// (the subnormal normalize loop, `exp` starting at -14). FNA has no
/// exponent-31 special case: exp field 31 maps like any other exponent to
/// `(31 - 15) + 127 = 143` (0x8f, a 2^16 scale) with the payload riding the
/// mantissa shift, so `0x7c00` unpacks to `65536.0f` and `0x7e00` to
/// `98304.0f`, not Inf/NaN (pinned by the test below).
pub fn half_unpack(value: u16) -> f32 {
    let mut mantissa = (value & 1023) as u32;
    let mut exp: u32 = 0xffff_fff2; // -14
    let rst = if (value & 0x7c00) == 0 {
        if mantissa != 0 {
            while (mantissa & 1024) == 0 {
                exp = exp.wrapping_sub(1);
                mantissa <<= 1;
            }
            mantissa &= 0xffff_fbff;
            (((value as u32 & 0x8000) << 16) | (exp.wrapping_add(127) << 23))
                | (mantissa << 13)
        } else {
            (value as u32 & 0x8000) << 16
        }
    } else {
        (((value as u32 & 0x8000) << 16)
            | (((((value as u32 >> 10) & 0x1f).wrapping_sub(15)).wrapping_add(127)) << 23))
            | (mantissa << 13)
    };
    f32::from_bits(rst)
}

/// `HalfVector2.PackHelper` (`HalfVector2.cs:94-97` in the FNA tree): x in
/// the low 16 bits, y in the high 16.
pub fn pack_half_vector2(x: f32, y: f32) -> u32 {
    half_pack(x) as u32 | ((half_pack(y) as u32) << 16)
}

/// `HalfVector2.ToVector2` (`HalfVector2.cs:37-43`): the inverse split.
pub fn unpack_half_vector2(packed: u32) -> (f32, f32) {
    (
        half_unpack(packed as u16),
        half_unpack((packed >> 16) as u16),
    )
}

/// `msg 106 PoofOfSmoke`'s body (`NetMessage.cs:1430-1432`): one `uint` —
/// `new HalfVector2(number, number2).PackedValue`, the poof position in two
/// float16s. Sent by the host at the slime-transform poof
/// (`Projectile.cs:14742-14746`), the critter poof (`NPC.cs:79882-79887`)
/// and the wiring lamps (`Wiring.cs:826`, `:2276`, `:2330`, `:2398`); the
/// client replays `Utils.PoofOfSmoke` (`MessageBuffer.cs:3742-3751`,
/// `Utils.cs:1078-1093` — the gore/dust burst, parked for S1-I-4). The
/// payload keeps the packed bits so the wire is byte-exact; use
/// [`pack_half_vector2`]/[`unpack_half_vector2`] at the seams.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PoofOfSmoke {
    pub packed: u32,
}

/// `msg 100 TeleportNPCThroughPortal`'s body (`NetMessage.cs:1391-1400`):
/// `(ushort)number` (the NPC slot), `(short)number4` (the portal color index
/// `owner * 2 + ai[1]`, `PortalHelper.cs:181`), `number2`/`number3` (the
/// destination floats) then `WriteVector2(nPC2.velocity)` — the NPC's
/// *current* velocity, read from the live entity at send time, NOT the
/// destination floats echoed back. The host sends it after the portal-gun
/// (type 602) pulls an NPC through (`PortalHelper.cs:195-204`, followed by a
/// `23` NPCInfo push); the client flips the color parity
/// (`num145 + (num145 % 2 == 0 ? 1 : -1)`), teleports with style 4, overwrites
/// the velocity and zeroes `netOffset` (`MessageBuffer.cs:3598-3610` — the
/// apply arm, parked for S1-I-4). Server→client only.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NpcPortalTeleport {
    pub npc: u16,
    pub color_index: i16,
    pub x: f32,
    pub y: f32,
    pub velocity_x: f32,
    pub velocity_y: f32,
}

/// `msg 103 WorldFightMode`'s body (`NetMessage.cs:1413-1416`): the two
/// `NPC` statics as raw ints — `MaxMoonLordCountdown` then `MoonLordCountdown`
/// (`NPC.cs:6031-6033`). Sent by the apocalypse start (`WorldGen.cs:86755`)
/// and the join push (`MessageBuffer.cs:868`); the client stores both
/// (`:3708-3714`). Server→client only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MoonlordCountdown {
    pub max: i32,
    pub countdown: i32,
}

/// `msg 112 SpecialFX`'s body (`NetMessage.cs:1454-1461`): `(byte)` effect
/// kind, `(int)` x, `(int)` y, `(byte)` number4, `(short)` number5,
/// `(byte)` number6. Kind 1 = tree-grow FX (number4 = treeHeight,
/// number5 = passStyle, number6 = the shake flag — `WorldGen.cs:29375`,
/// the shake variant `:63412`); kind 2 = fairy critter effects (number5 =
/// `type - 583`, `NPC.cs:48584`). The reader tests number6 `== 1`
/// (`MessageBuffer.cs:3924`) and relays kind 1 verbatim (`:3932-3935`).
/// Server→client only — every send site is a `netMode == 2` arm; the
/// reader's relay branch covers a host receiving one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpecialFx {
    pub effect: u8,
    pub x: i32,
    pub y: i32,
    pub b4: u8,
    pub s5: i16,
    pub b6: u8,
}

/// `msg 113 DD2EventSummonCrystal`'s body (`NetMessage.cs:1462-1465`):
/// `(short)` x, `(short)` y — the crystal's tile coords. The client sends
/// it when placing the eternia crystal (`DD2Event.SummonCrystal`,
/// `DD2Event.cs:574-577`); the host checks `WouldFailSpawningHere` and
/// summons on the sender (`MessageBuffer.cs:3841-3854`, gated on
/// `!snowMoon && !pumpkinMoon`). Client→server only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CrystalInvasionStart {
    pub x: i16,
    pub y: i16,
}

/// `msg 36 SyncPlayerZone`'s body (`NetMessage.cs:941-952`): the player id,
/// the five `zone1..5` BitsBytes (`Player.cs:1364-1372`) then
/// `(byte)townNPCs` (`Player.cs:1412` is an `int`; the writer truncates).
/// The server forces the id to the sender (`MessageBuffer.cs:2180-2184`),
/// stores the six bytes (`:2187-2192`) and relays (`:2199`); the
/// `zone5[0]` false→true edge spawns faelings host-side (`:2195-2198`,
/// `NPC.Spawner.SpawnFaelings` — WIRED W4-g48, `spawner::spawn_faelings`;
/// the Shimmerfly 677 spawn is roster-gated until the kind lands).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlayerZone {
    pub player_id: u8,
    pub zone1: BitsByte,
    pub zone2: BitsByte,
    pub zone3: BitsByte,
    pub zone4: BitsByte,
    pub zone5: BitsByte,
    /// `(byte)player.townNPCs` — the count of town NPCs near the player.
    pub town_npcs: u8,
}

// ---- S1-I-1 wave B: the world-sync region's payload bodies ----





// ---- S1-I-1 wave D94: the projectile family's support bodies (2nd half) ----

/// `msg 127 RemoveRevengeMarker`'s body (`NetMessage.cs:1548-1550`): one raw
/// `(int)` unique id; the client calls `NPC.RevengeManager.DestroyMarker`
/// (`MessageBuffer.cs:4152-4159`). The host relays the frame verbatim
/// (`NetMessage.cs:1680-1684`). (This is NOT the `66` player-heal body, whose
/// send path is `Projectile.cs:28513-28524`.) AUDIT a14-n08-4.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RemoveRevengeMarker {
    pub unique_id: i32,
}

/// `msg 141 LucyTheAxeMessage`'s body (`NetMessage.cs:1631-1638`):
/// `(byte)` message source, `(byte)` variation, the velocity floats, then
/// `(int)` x, `(int)` y — the position ints come AFTER the velocity on the
/// wire (`LucyAxeMessage.cs:133`'s send order). The client creates the
/// popup via `CreateFromNet(source, variation, new Vector2(x, y), velocity)`
/// (`MessageBuffer.cs:4278`); the host relays verbatim (`:4274`). Both
/// directions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LucyPopup {
    pub source: u8,
    pub variation: u8,
    pub velocity_x: f32,
    pub velocity_y: f32,
    pub x: i32,
    pub y: i32,

}
// ---- S1-I-1 wave B (W4-d92): the NPC family's second half ----


#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ManaEffect {
    pub player_id: u8,
    pub amount: i16,
}



/// `msg 137 RequestNPCBuffRemoval`'s body (`NetMessage.cs:1616-1619`):
/// `(short)` npc slot + `(ushort)` buff type. The host gates the slot to
/// `0..Main.maxNPCs` then runs `RequestBuffRemoval` (`MessageBuffer.cs:4222-4227`);
/// the client sends it from `NPC.RequestBuffRemoval` behind the
/// `BuffID.Sets.CanBeRemovedByNetMessage` gate (`NPC.cs:89987-89998`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NpcBuffRemovalRequest {
    pub npc: i16,
    pub buff_type: u16,
}

/// `msg 153 NPCDebuffDamage`'s body (`NetMessage.cs:1682-1685`): `(byte)` npc
/// slot + `(short)` damage. BOTH sides apply `GetHurtByDebuff` and the host
/// relays to the others (`MessageBuffer.cs:4516-4522`); the damage lands on
/// `realLife` when set, the immortal gate skips the subtraction, and a
/// life ≤ 0 is floored to 1 + a 9999 `StrikeNPCNoInteraction`
/// (`NPC.cs:93126-93150`). Vanilla send sites are host-side only (the
/// electric-eel pulse, `NPC.cs:93115`/`:93119-93122`), but the reader consumes
/// the body in every netMode (`MessageBuffer.cs:4514-4523`), so the codec
/// carries both directions (a client-sent 153 is applied + relayed by the host).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NpcDebuffDamage {
    pub npc: u8,
    pub damage: i16,
}


/// `msg 92 SyncExtraValue`'s body (`NetMessage.cs:1351-1356`): `(short)` npc
/// slot, `(int)` value, `(float)` x, `(float)` y (the writer's `number3` /
/// `number4` are floats — the reader `ReadSingle`s them,
/// `MessageBuffer.cs:3446-3447`). The value is a DELTA on the client→host
/// leg (the host does `extraValue += num229` then relays the accumulated
/// total, `MessageBuffer.cs:3457-3458`) and the TOTAL on the host→client
/// leg (the client assigns it and pings the coins at (x, y), `:3452-3453`).
/// Sent when a dropped coin is absorbed by a town NPC
/// (`WorldItem.cs:1186-1194`, the `netMode != 0` branch).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NpcExtraValue {
    pub npc: i16,
    pub value: i32,
    pub x: f32,
    pub y: f32,
}
// ---- W4-d97 (S1-I-1 player-family SECOND half): the high-region bodies ----
// Bodies + codecs only; the dispatcher apply/relay arms stay parked (S1-I-4).













/// `msg 108 WiredCannonShot`'s body (`NetMessage.cs:1433-1441`):
/// `(short)number` (damage), `number2` (knockback float), `(short)number3`
/// (tile x), `(short)number4` (tile y), `(short)number5` (the cannon angle
/// 0..8), `(short)number6` (the ammo id) then `(byte)number7` (the owner
/// player). Sent by the host when a wire fires a cannon / bunny cannon
/// (ammo 4/5) owned by a remote player — `WorldGen.ShootFromCannon`
/// redirects instead of spawning (`WorldGen.cs:50689-50692`); the owning
/// client checks `num75 == Main.myPlayer` and replays the shot locally with
/// `fromWire: true` (`MessageBuffer.cs:3758-3773`, parked for S1-I-4).
/// Server→client only, addressed to one owner (`remoteClient = owner`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WiredCannonShot {
    pub damage: i16,
    pub knockback: f32,
    pub x: i16,
    pub y: i16,
    pub angle: i16,
    pub ammo: i16,
    pub owner: u8,
}

// ---- S1-I-1 wave d95: the UUID / emote bodies ----


/// `msg 91 SyncEmoteBubble`'s body (`NetMessage.cs:1312-1350`): the bubble
/// id (`int`), the anchor kind byte, then — unless the kind is `255` (the
/// removal marker, `MessageBuffer.cs:3486-3495`) — the **per-kind** anchor
/// payload, the lifetime (`ushort`) and the emote byte. The anchor widths are
/// not uniform: kind 0 NPC writes `(ushort)whoAmI`, kind 1 Player writes
/// `(byte)whoAmI`, kind 2 Projectile writes the 4-byte `ProjectileKey`
/// (`writer.Write(((Projectile)…).key)`), kind 3 / a non-entity anchor writes
/// nothing at all (`NetMessage.cs:1321-1346`). The reader mirrors the same
/// widths (`MessageBuffer.cs:3496-3513`: ReadUInt16 / ReadByte / ReadInt32 /
/// nothing). AUDIT a14-g06-4 / a14-n08-2 / a14-n10-3.
///
/// The C# writer has NO metadata tail after the emote byte
/// (`NetMessage.cs:1347-1349`), and the reader ends at `ReadByte`
/// (`MessageBuffer.cs:3515-3516`) — the `metadata` short the port used to
/// emit for a negative emote was an invention; it is no longer written
/// (AUDIT a14-n08-3). The field stays for the existing `netglue` builders.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EmoteBubble {
    pub id: i32,
    /// `255` = remove the bubble; else 0 NPC / 1 Player / 2 Projectile.
    pub anchor_kind: u8,
    /// The anchor's entity index: `whoAmI` for kinds 0/1, the full 32-bit
    /// `ProjectileKey` (spawner bits 0-7 | index bits 8-17 | generation bits
    /// 18-31) for kind 2 — written/read verbatim as `(int)key`
    /// (`NetMessage.cs:1336`, `MessageBuffer.cs:3506-3508`).
    pub anchor_index: u32,
    /// `lifeTime`/`lifeTimeStart` (`MessageBuffer.cs:3515`).
    pub life_time: u16,
    /// The emote id as the writer's `(byte)emote`; the wire byte widens
    /// unsigned on read.
    pub emote: i32,
    /// UNUSED — kept only so the existing `netglue` literals still build. The
    /// C# case 91 has no metadata field on the wire (a14-n08-3).
    pub metadata: i16,
}

impl EmoteBubble {
    /// The removal frame (`MessageBuffer.cs:3490-3495`, case 91 at
    /// `:3480-3533`): id + `255`, no tail. The C# has no dedicated remove
    /// send site — the shape is the reader's removal arm.
    pub fn removal(id: i32) -> Self {
        Self {
            id,
            anchor_kind: 255,
            anchor_index: 0,
            life_time: 0,
            emote: 0,
            metadata: 0,
        }
    }
}

// ---- W4-d96 (S1-I-1 player-family first half): the low-region bodies ----
// Bodies + codecs only; the dispatcher apply/relay arms stay parked (S1-I-4).




/// `msg 41 ItemRotationAndAnimation`'s body (`NetMessage.cs:964-969`): the
/// player id, the `itemRotation` float (`Player.cs:1498`), `(short)itemAnimation`
/// and `(short)itemAnimationMax` (`Player.cs:3014` — both are `int`s; the
/// writer truncates). The server forces the id to the sender, stores all three
/// fields, re-derives `channel`/`reuseDelay` from the selected item and relays
/// (`MessageBuffer.cs:2344-2362`). AUDIT a14-g05-1 / a14-n11-1 / a14-n12-1 /
/// a14-n14-2 — the third short was missing, so a peer's swing max stayed 0.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ItemAnim {
    pub player_id: u8,
    pub rotation: f32,
    pub animation: i16,
    /// `(short)itemAnimationMax` — the swing length the peer's render needs
    /// (`MessageBuffer.cs:2354`).
    pub animation_max: i16,
}


// ---- S1-I-1 wave E: the event/misc tail bodies (W4-d99) ----








/// `msg 96 TeleportPlayerThroughPortal`'s body (`NetMessage.cs:1367-1376`):
/// `(byte)` player, `(short)` number4 (the portal color index
/// `owner * 2 + ai[1]`, `PortalHelper.cs:181`), the destination floats, then
/// `WriteVector2(player.velocity)` — the player's *current* velocity read
/// from the live entity at send time, NOT the destination echoed back.
/// The portal-gun's owner client sends it after teleporting itself
/// (`PortalHelper.cs:188-192`, followed by a `13` push); the host relays
/// (`MessageBuffer.cs:3646-3649`), the client flips the color parity
/// (`num184 + (num184 % 2 == 0 ? 1 : -1)`), teleports style 4 and overwrites
/// the velocity (`:3642-3645`, parked for S1-I-4). Both directions — the
/// NPC twin (100) rides d94.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerPortalTeleport {
    pub player: u8,
    pub color_index: i16,
    pub x: f32,
    pub y: f32,
    pub velocity_x: f32,
    pub velocity_y: f32,
}




/// `msg 116 DD2EventTimeLeftUntilWaveStart`'s body (`NetMessage.cs:1466-1468`):
/// one raw `(int)` — `DD2Event._timeLeftUntilSpawningBegins`
/// (`DD2Event.SetEnemySpawningOnHold`, `DD2Event.cs:947-950`, host-only
/// send). The client stores `TimeLeftBetweenWaves`
/// (`MessageBuffer.cs:3963-3966`). Server→client only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CrystalInvasionWait {
    pub time_left: i32,
}



// ===========================================================================
// Messages
// ===========================================================================

/// Client→server messages. The handshake ids are 1:1; the internal events
/// (200+) are `netglue`'s ad-hoc protocol until M6-NET-2.
#[derive(Clone, Debug)]
pub enum C2s {
    /// `1 Connect` — the version literal (`MessageBuffer.cs:203`).
    Connect(String),
    /// `38 Password` — the server password, sent after `37 PasswordRequest`.
    Password(String),
    /// `4 PlayerInfo` — this client's identity.
    PlayerInfo(PlayerInfo),
    /// `5 PlayerInventory` — one inventory slot. The wire carries the
    /// sender's id first (`NetMessage.cs:201`); the server forces it to the
    /// sender on read (`MessageBuffer.cs:409-412`).
    Inventory {
        player_id: u8,
        slot: i16,
        item: NetItem,
    },
    /// `6 WorldRequest` — no body.
    WorldRequest,
    /// `8 SpawnRequest` — the requested spawn.
    SpawnRequest(SpawnRequest),
    /// `12 PlayerSpawn` — where this client spawned.
    PlayerSpawn(PlayerSpawn),
    /// `14 PlayerActive` — SERVER→CLIENT ONLY in C#: the reader breaks
    /// immediately unless `Main.netMode == 1` (`MessageBuffer.cs:1113-1146`;
    /// the host reads the two bytes and does not override the id), and every
    /// sender is server-side (`NetMessage.cs:2948-2951` / `:3014-3019`).
    /// Never sent by a client; kept only as an ignored/never-emitted frame
    /// (`netglue` drops it, AUDIT a14-g02-10).
    PlayerActive {
        player_id: u8,
        active: bool,
    },
    /// `16 PlayerHP` — this client's health (same id override, `:519-523`).
    PlayerHp {
        player_id: u8,
        hp: i16,
        max_hp: i16,
    },
    /// `13 PlayerState` — this client's per-tick state (the C#'s
    /// `TrySyncingInput`/heartbeat sends, `Player.cs:6852-6916`,
    /// `Main.cs:64522-64529`).
    PlayerState(PlayerState),
    /// `82` — a NetModule envelope: the module id plus the module's own body
    /// (`NetPacket.cs:19-42`'s header; `netglue` dispatches by module id).
    NetModule {
        module: u16,
        body: Vec<u8>,
    },
    /// `28 NPCStrike` — this client's hit on an NPC (`NPC.StrikeNPC`'s
    /// `fromNet: false` send, `NPC.cs:81218`).
    NpcStrike(NpcStrike),
    /// `70 BugCatching` (`MessageID.cs:153`) — this client's bug net caught
    /// the NPC in the host's slot (`NPC.CatchNPC`'s `netMode == 1` arm,
    /// `NPC.cs:79901-79905`).
    CatchNpc {
        npc: i16,
    },
    /// `71 BugReleasing` (`MessageID.cs:155`) — this client released a
    /// captured critter at the world point (`NPC.ReleaseNPC`'s
    /// `netMode == 1` arm, `NPC.cs:80109-80112`).
    ReleaseNpc {
        x: i32,
        y: i32,
        npc_type: i16,
        style: u8,
    },
    /// `27 Projectile` — this client's own projectile state (the owner's
    /// machine simulates and sends, `Projectile.cs:17210-17244`).
    Projectile(Box<ProjectileState>),
    /// `29` — one of this client's projectiles is gone
    /// (`Projectile.cs:77254-77257`): the key plus the **entry** position
    /// (`NetMessage.cs:852-855` writes `Vector2(number2, number3)`; the
    /// owner-gated `Kill` tail passes the entry snapshot, `Projectile.cs:77256`).
    /// The NaN/NaN pair is the silent-deactivate variant
    /// (`Projectile.cs:16697`, the host's case-95 relay passes 0/0).
    ProjectileDead {
        key: i32,
        x: f32,
        y: f32,
    },
    /// `95 MurderSomeoneElsesPortal` — this client's new portal intersected
    /// a peer's portal projectile (`PortalHelper.cs:364-367`): the peer's
    /// owner id and the portal form (`ai[1]`), so the host can kill the
    /// matching type-602 slot (`MessageBuffer.cs:3612-3630`).
    MurderPortal {
        owner: u16,
        form: u8,
    },
    /// `128 LandGolfBallInCup` — this client's golf ball dropped into a cup
    /// (`GolfHelper.ContactListener.PutBallInCup`, `GolfHelper.cs:107-110`,
    /// `netMode == 1` only); the host relays it with `ignoreClient = owner`
    /// (`MessageBuffer.cs:4058-4074`).
    GolfBallInCup(GolfBallInCup),
    /// `109 MassWireOperation` — this client's Grand Design / Multicolor
    /// Wrench drag (`Projectile.cs:72060`, `Player.cs:46911`); the host runs
    /// the operation for the sender (`MessageBuffer.cs:3774-3788`).
    MassWireOperation(MassWireOperation),
    /// `154 Ping` - this client's RTT probe, no body (`Net/Ping.cs:31`).
    Ping,
    /// `132 PlayLegacySound` - a client's sound relay request. The vanilla
    /// host ignores it (`MessageBuffer.cs:4134-4146` is client-only), but
    /// the body is decoded so the peer is not kicked (L7-9/L7-8).
    PlayLegacySound(PlayLegacySound),
    /// `31 RequestChestOpen` - ask the host for a chest's contents
    /// (`Player.cs:32897`/`:33116`).
    ChestOpenRequest(ChestOpenRequest),
    /// `32 SyncChestItem` - one chest slot this client changed
    /// (`Player.cs:31520`, the `1023` violin cases; `NetMessage.cs:1878`'s
    /// chest drops).
    ChestItem(ChestItem),
    /// `34 ChestUpdates` - this client mined/placed a container
    /// (`Player.cs:53785-53796`'s destroy asks, `Chest.cs:577-583`'s place
    /// asks; S1-I-1 wave I).
    ChestUpdates(ChestUpdates),
    /// `46 OpenSignRequest` - a client asks for a sign's text
    /// (`Player.cs:32720`).
    SignRequest(SignRequest),
    /// `47 OpenSignResponse` - a client submitted a sign's new text
    /// (`Main.SubmitSignText`, `Main.cs:40694-40704`).
    SignData(SignData),
    /// `33 SyncPlayerChest` - a client set the open chest / its rename
    /// (`Player.cs:32885`, `:33099`).
    PlayerChest(PlayerChest),
    /// `50 PlayerBuffs` - this client's buff ids (`Main.cs:17675`).
    PlayerBuffs(PlayerBuffs),
    /// `59 HitSwitch` - a client tripped a switch (`Collision.cs:3303-3304`,
    /// `Player.cs:32178` and the other `HitSwitch` call sites).
    HitSwitch(HitSwitch),
    /// `53 AddNPCBuff` - a client applied a buff to an NPC
    /// (`NPC.AddBuff`'s `netMode == 1` send, `NPC.cs:89932-89935`).
    AddNpcBuff(AddNpcBuff),
    /// `56 UniqueTownNPCInfoSyncRequest` - a client asks for a town NPC's
    /// given name + variation (`NPC.cs:90564`; the host answers `:2626`).
    /// W4-g49.
    UniqueTownNpcInfo(UniqueTownNpcInfo),
    /// `61 SpawnBossInvader` - a client used a boss/event summon item
    /// (`Player.ItemCheck_UseBossSpawners`/`UseEventItems`). W4-g49.
    SpawnBossEvent(SpawnBossEvent),
    /// `63 SyncTilePaintOrCoating` - a client painted/coated a tile
    /// (`WorldGen.paintTile`/`paintCoatTile`). W4-g49.
    TilePaint(TilePaint),
    /// `64 SyncWallPaintOrCoating` - a client painted/coated a wall
    /// (`WorldGen.paintWall`/`paintCoatWall`). W4-g49.
    WallPaint(TilePaint),
    /// `65 TeleportEntity` - a client teleported (kind 0/2) or acks the
    /// host's teleport (kind 3). W4-g49.
    TeleportEntity(TeleportEntity),
    /// `66 Unknown66` - this client's Moon Leech Clot healed its owner
    /// (`Projectile.cs:28513-28524`). W4-g49.
    HealPlayer(HealPlayer),
    /// `68 Unknown68` — the client's UUID string, pushed right after
    /// `4 PlayerInfo` in the `3 PlayerId` join arm. W4-g49.
    ClientUuid(ClientUuid),
    /// `73 RequestTeleport` - a client used a conch/potion/shellphone
    /// (`Player.cs:43029`/`:43062`/`:43103`/`:6069`). W4-g49.
    RequestTeleport(RequestTeleport),
    /// `75 AnglerQuestFinished` - a client finished today's angler quest
    /// (`Main.cs:40254`). No body. W4-g49.
    AnglerQuestFinished,
    /// `30 TogglePVP` - a client flipped its PvP flag
    /// (`Main.cs`'s PvP toggle; `MessageBuffer.cs:1851-1867` relays it).
    TogglePvp(TogglePvp),
    // (`35 PlayerHeal` / `36 SyncPlayerZone` are the W4-d96 variants below —
    // keep-one dedupe at the g48 merge.)
    /// `42 Unknown42` - a client's mana sync (`Player.cs`'s mana sends;
    /// `MessageBuffer.cs:2290-2306`).
    PlayerMana(PlayerMana),
    /// `45 TeamChange` - a client changed team (`MessageBuffer.cs:2325-2364`).
    TeamChange(TeamChange),
    /// `157 TeamChangeFromUI` — a client clicked the team UI
    /// (`Main.cs:42766`); the shared reader arm relays as 45 and runs the
    /// team-spawn tail for 157 (`MessageBuffer.cs:2342`/`:2355-2363`).
    TeamChangeFromUi(TeamChange),
    /// `60 Unknown60` - an NPC's household banner, the join bundle's
    /// `SendNPCHousesAndTravelShop` push (`NetMessage.cs:2845`).
    NpcHouse(NpcHouse),
    /// `142 SyncProjectileTrackers` - a client's piggy-bank / void-lens
    /// trackers (`MessageBuffer.cs:4282-4297` relays them).
    ProjectileTrackers(ProjectileTrackers),
    /// `147 SyncLoadout` - a client switched loadout
    /// (`MessageBuffer.cs:4434-4449` relays it).
    SyncLoadout(SyncLoadout),
    /// `130 FishOutNPC` - a client fished an NPC out at the tile point
    /// (`Player.cs:52423-52426`; the host spawns, `MessageBuffer.cs:4086-4121`).
    FishOutNpc(FishOutNpc),
    /// `137 RequestNPCBuffRemoval` - a client asks the host to drop an NPC
    /// buff (`NPC.cs:89995-89998`; `MessageBuffer.cs:4219-4229`).
    NpcBuffRemovalRequest(NpcBuffRemovalRequest),
    /// `92 SyncExtraValue` - a coin pickup's credit delta for a town NPC
    /// (`WorldItem.cs:1193`); the host accumulates + relays the total
    /// (`MessageBuffer.cs:3535-3555`).
    NpcExtraValue(NpcExtraValue),
    // ---- S1-I-1 wave B: the world-sync region (bodies + codecs; the
    // dispatcher arms are S1-I-4) ----
    /// `17 TileManipulation` - a client's single-tile edit
    /// (`Player.cs:39626`, `DelegateMethods.cs:515`; host relay
    /// `MessageBuffer.cs:1285`).
    TileEdit(TileEdit),
    /// `19 ToggleDoorState` - a client opened/closed a door/trapdoor/gate
    /// (`Player.cs:32844-32861`, `:32301-32310`; relay
    /// `MessageBuffer.cs:1330`).
    DoorToggle(DoorToggle),
    /// `125 SyncTilePicking` - a client's pickaxe hit on a tile
    /// (`MessageBuffer.cs:4126-4145` overrides the id and relays).
    TilePicking(TilePicking),
    /// `159 RequestSection` - a client asks for a section
    /// (`Player.cs:41534`, `WorldItem.cs:375`); the writer writes `short`s,
    /// the reader reads `ushort`s (`MessageBuffer.cs:4563-4570`).
    SectionRequest {
        section_x: u16,
        section_y: u16,
    },

    /// `99 MinionRestTargetUpdate` - this client's minion rest point moved
    /// (`Main.cs:17678-17681`); the host overrides the id + relays
    /// (`MessageBuffer.cs:3570-3583`).
    MinionRestTarget(MinionRestTarget),
    /// `115 MinionAttackTargetUpdate` - this client's minion attack target
    /// changed (`Main.cs:17682-17685`); the host overrides + relays
    /// (`MessageBuffer.cs:3584-3597`).
    MinionAttackTarget(MinionAttackTarget),
    /// `35 PlayerHeal` - a client's heal effect (`Player.HealEffect`'s
    /// broadcast, `Player.cs:4522-4529`; `MessageBuffer.cs:2160-2177`).
    PlayerHeal(PlayerHeal),
    /// `40 SyncTalkNPC` - a client started/stopped talking to an NPC
    /// (`Player.SetTalkNPC`, `Player.cs:4375`; `MessageBuffer.cs:2256-2270`).
    TalkNpc(TalkNpc),
    /// `36 SyncPlayerZone` - a client's zone flags changed
    /// (`Main.cs:17634`'s change test, the 900-tick heartbeat `:64533`;
    /// `MessageBuffer.cs:2178-2201`).
    PlayerZone(PlayerZone),
    /// `41 ItemRotationAndAnimation` - a client's aimed-item rotation
    /// (`Player.cs:43693`/`:47374`/`:47380` beside a `13`;
    /// `MessageBuffer.cs:2271-2289`).
    ItemAnim(ItemAnim),
    /// `43 ManaEffect` - a client's mana effect (`Player.ManaEffect`'s
    /// broadcast, `Player.cs:4531-4538`; `MessageBuffer.cs:2307-2324`).
    ManaEffect(ManaEffect),
    /// `58 InstrumentSound` — a client played its held instrument
    /// (`Player.cs:46544` etc.; host id-force + relay
    /// `MessageBuffer.cs:2642-2650`). W4-g49 (from W4-f21).
    InstrumentSound(InstrumentSound),
    /// `76 QuestsCountSync` — a client's quest/golf counts (the reader
    /// accepts them from a peer or `ServerSideCharacter`,
    /// `MessageBuffer.cs:3164-3182`).
    QuestsCountSync(QuestsCountSync),
    /// `79 PlaceObject` — a client placed a multi-tile object
    /// (`Player.cs:40147`/`:45819`, `Projectile.cs:25356` via
    /// `SendObjectPlacement`; host gate + relay
    /// `MessageBuffer.cs:3192-3215`).
    PlaceObject(PlaceObject),
    /// `48 LiquidUpdate` — a client's single-tile liquid change
    /// (`NetMessage.sendWater`'s `netMode == 1` arm, `NetMessage.cs:2782`;
    /// reader `MessageBuffer.cs:2407-2446`). Deprecated in favour of module
    /// 82's liquid stream, but the arm is live.
    LiquidUpdate(LiquidUpdate),
    /// `52 LockAndUnlock` — a client unlocked/locked a chest or door
    /// (`Player.cs:32813`/`:33197`/`:41660`; host apply + relay
    /// `MessageBuffer.cs:2531-2564`). The send sites are all `netMode == 1`;
    /// the host relay (`:2541`/`:2550`/`:2559`) carries it back to the
    /// clients as S2c (the reader applies on both sides).
    LockAndUnlock(LockAndUnlock),
    /// `84 PlayerStealth` - this client's stealth value
    /// (`MessageBuffer.cs:3246-3260` forces the id and relays; W4-g50).
    PlayerStealth(PlayerStealth),
    /// `87 TileEntityPlacement` - a client placed a tile entity
    /// (`TETrainingDummy.Hook_AfterPlacement` etc.;
    /// `MessageBuffer.cs:3294-3305` places it and answers with 86; W4-g50).
    TileEntityPlacement(TileEntityPlacement),
    /// `89 ItemFrameTryPlacing` - a client placed an item into a frame
    /// (`TEItemFrame.PlaceItemInFrame`, `TEItemFrame.cs:154`;
    /// `MessageBuffer.cs:3377-3393`; W4-g50).
    ItemFrameTryPlacing(TryPlacingItem),
    /// `96 TeleportPlayerThroughPortal` — the portal-gun owner's self
    /// teleport (`PortalHelper.cs:188-192`); the host forces the id to the
    /// sender and relays (`MessageBuffer.cs:3631-3651`; W4-g50).
    PlayerPortalTeleport(PlayerPortalTeleport),
    /// `102 NebulaLevelupRequest` - this client picked up a nebula booster
    /// (`Player.cs:35052`; `MessageBuffer.cs:3654-3660` relays; W4-g50).
    NebulaLevelupRequest(NebulaLevelupRequest),
    /// `105 GemLockToggle` - this client toggled a gem lock
    /// (`Player.cs:32547`/`:32559`; `MessageBuffer.cs:3736-3741` runs
    /// `WorldGen.ToggleGemLock`; W4-g50).
    GemLockToggle(GemLockToggle),
    /// `111 ToggleParty` — this client asked to toggle the manual party
    /// (`BirthdayParty.cs:154`); the host flips it (`MessageBuffer.cs:3809-
    /// 3814`; W4-g50). No body.
    ToggleParty,
    /// `113 CrystalInvasionStart` — this client placed the eternia crystal
    /// (`DD2Event.cs:574-577`); the host summons on the sender
    /// (`MessageBuffer.cs:3841-3854`; W4-g50).
    CrystalInvasionStart(CrystalInvasionStart),
    /// `117 PlayerHurtV2` — this client was hurt (`Player.Hurt`'s net send);
    /// the host applies + relays (`MessageBuffer.cs:3867-3886`; W4-g50).
    PlayerHurtV2(PlayerHurtV2),
    /// `118 PlayerDeathV2` — this client died (`Player.KillMe`'s net send);
    /// the host forces the id, applies + relays (`MessageBuffer.cs:3887-
    /// 3904`; W4-g50).
    PlayerDeathV2(PlayerDeathV2),
    /// `120 Emoji` — this client sent an emote (`MakeLocalPlayerEmote`'s
    /// `netMode != 0` arm, `EmoteBubble.cs:289`); the host validates + bubbles
    /// it (`MessageBuffer.cs:4008-4022`; W4-g50).
    Emoji(Emoji),
    /// `85 QuickStackChests` — this client's quick-stack ask
    /// (`QuickStacking.SendQuickStackToNearbyChests`, `QuickStacking.cs:287-297`);
    /// the host runs the transfer (`MessageBuffer.cs:3261-3266`; W4-g50).
    QuickStackRequest(QuickStackRequest),
    /// `94 DevCommands` — a debug-command sync / quickload probe
    /// (`DebugOptions.SyncToJoiningPlayer`, `DebugOptions.cs:64-72`);
    /// the reader gates on `enableDebugCommands` (`MessageBuffer.cs:3556-3611`;
    /// W4-g50).
    DevCommands(DevCommands),
    /// `134 UpdatePlayerLuckFactors` - a client's luck factors
    /// (`Player.UpdateLuck`'s `luckNeedsSync` send, `Player.cs:29048`; the
    /// host applies + relays, `MessageBuffer.cs:4164-4193`).
    UpdatePlayerLuckFactors(UpdatePlayerLuckFactors),
    /// `140 SetMiscEventValues` - kinds 1/2 are the CLIENT's town-slime
    /// transform requests (`NPC.TransformCopperSlime`/`TransformElderSlime`'s
    /// `netMode == 1` arms, `NPC.cs:19164`/`:19140`); the host applies
    /// (`MessageBuffer.cs:4250-4260`). Kind 0 is host-sent only (the credits
    /// roll, `S2c::MiscEventValue`).
    MiscEventValue(MiscEventValue),
    /// `51 MiscDataSync` - a client's sundial/moondial/rod/mimic ask
    /// (`MessageBuffer.cs:2482-2530`; kind 2 echoes back).
    MiscDataSync(MiscDataSync),
    /// `141 LucyTheAxeMessage` - a talking-axe popup
    /// (`LucyAxeMessage.cs:133`; the host relays, `:4274`).
    LucyPopup(LucyPopup),
    /// `143 DD2EventSkipWaitTime` - a client asked to skip the DD2 wait,
    /// no body (`DD2Event.cs:1790`, `MessageBuffer.cs:4298-4303`).
    CrystalInvasionSkip,
    /// `150 SpectatePlayer` - a client (re)targets spectating
    /// (`Player.SetOrRequestSpectating`, `Player.cs:17252`; the host arm
    /// `MessageBuffer.cs:4467-4491`).
    SpectatePlayer(SpectatePlayer),
    /// `138 ClientSyncedInventory` — the client's "inventory sweep done"
    /// notice, bodyless (`Main.cs:17700`); NO reader case — the default
    /// arm drops it (`MessageBuffer.cs:4637-4642`). C2s-only. W4-g51 f21.
    ClientSyncedInventory,
    /// `152 ItemUseSound` — a client used an item with a sound
    /// (`Player.cs:51692`; host id-force + relay
    /// `MessageBuffer.cs:4492-4513`). Both directions. W4-g51 f21.
    ItemUseSound { player_id: u8 },
    /// `161 HostToken` — the client's host-token claim, pushed in the
    /// join bundle when set (`MessageBuffer.cs:275`; host compare
    /// `:4579-4584`). Gate-whitelisted pre-spawn (`:165`). C2s-only.
    /// W4-g51 f21.
    HostToken(String),
    /// `121 TEDisplayDollDataSync` — a client changed a display-doll slot
    /// or pose (`MessageBuffer.cs:3920-3941`). Both directions. W4-g51.
    DisplayDollSync(DisplayDollSync),
    /// `122 RequestTileEntityInteraction` — a client opened/closed a
    /// tile-entity interaction (`MessageBuffer.cs:3942-3977`). Both
    /// directions. W4-g51.
    TileEntityInteraction(TileEntityInteraction),
    /// `123 WeaponsRackTryPlacing` — a client placed an item on a weapon
    /// rack (`MessageBuffer.cs:3978-3994`, host-only). C2s-only. W4-g51.
    WeaponsRackTryPlacing(TryPlacingItem),
    /// `124 TEHatRackItemSync` — a client changed a hat-rack slot/dye
    /// (`MessageBuffer.cs:3995-4022`). Both directions. W4-g51.
    HatRackItemSync(HatRackItemSync),
    /// `133 FoodPlatterTryPlacing` — a client placed food on a platter
    /// (`MessageBuffer.cs:4147-4163`, host-only). C2s-only. W4-g51.
    FoodPlatterTryPlacing(TryPlacingItem),
    /// `144 RequestQuestEffect` — the client's Stardew-dryad ask,
    /// bodyless (`MessageBuffer.cs:4304-4309`, host-only). C2s-only.
    /// W4-g51.
    RequestQuestEffect,
    /// `149 DeadCellsDisplayJarTryPlacing` — a client placed an item in
    /// a Dead Cells display jar (`MessageBuffer.cs:4344-4360`, host-only).
    /// C2s-only. W4-g51.
    DeadCellsJarTryPlacing(TryPlacingItem),
    /// `156 TELeashedEntityAnchorPlaceItem` — a client placed an item on
    /// a kite/critter anchor (`MessageBuffer.cs:4545-4555`, host-only).
    /// C2s-only. W4-g51.
    LeashedAnchorPlaceItem(LeashedAnchorPlaceItem),
    /// `39 ReleaseItemOwnership` — a client releases its item reservation
    /// (`WorldItem.FindOwner`'s `netMode == 1` arm, `WorldItem.cs:256`;
    /// reader `MessageBuffer.cs:2232-2255`).
    ReleaseItemOwnership(ReleaseItemOwnership),
    /// `55 AddPlayerBuffPvP` - a client applied a PvP debuff to a peer
    /// (`Player.AddBuff`'s remote branch, `Player.cs:5269-5275`;
    /// `MessageBuffer.cs:2594-2611`). W4-c27.
    PlayerBuffPvp(PlayerBuffPvp),
    /// `62 SyncDodge` - a client's dodge fired (`Player.NinjaDodge`/
    /// `ShadowDodge`/`BrainOfConfusionDodge`/`DoMysticSashDodge`'s sends;
    /// `MessageBuffer.cs:2879-2908`). W4-c27.
    SyncDodge(SyncDodge),
    // ---- port stand-ins that ride reference bodies (AUDIT a14-n01-3) ----
    /// The client's tile/wall/paint request. `kind` 0-3 are the C# `17`
    /// kinds (`x`/`y` clamp to the wire `short`); 4-7 are the port's
    /// paint/coat pair, sent as `63`/`64` (`NetMessage.cs:1091-1096`).
    Edit {
        x: i32,
        y: i32,
        kind: u8,
        tile: u16,
        /// `num153` — the `17` body's trailing style byte (`PlaceTile`'s
        /// style, `ReplaceTile`'s `style`; `MessageBuffer.cs:1173`/`:1177`,
        /// `NetMessage.cs:530-536`'s `(byte)number5`).
        style: u8,
    },
    /// The client's pickup ask — the host half of `151`
    /// (`MessageBuffer.cs:1589-1603`): `drop` is the item slot.
    Pickup {
        drop: u32,
    },
    /// `164 PlayerPlatformInfo` — the client's platform account id, sent in
    /// the join burst right after the loadout row (`MessageBuffer.cs:278`).
    PlayerPlatformInfo(PlayerPlatformInfo),
    /// `165 CustomServerAck` — the client's echo of a host 165
    /// (`MessageBuffer.cs:4585-4593`: a client reads the 7-bit int and
    /// mirrors it back via `TrySendData(165, -1, -1, null, number4)`; the
    /// host reads and drops it). C2s-only.
    CustomServerAck { ack: u32 },
    /// `153 NPCDebuffDamage` — a client-sent debuff drain (`(byte)` npc slot +
    /// `(short)` damage). The C# reader consumes the body in every netMode
    /// (`MessageBuffer.cs:4514-4524`) and the host applies `GetHurtByDebuff` +
    /// relays it; vanilla clients never send it (`NPC.cs:93115`), so this is
    /// the parity arm for non-vanilla peers.
    NpcDebuffDamage(NpcDebuffDamage),
    /// `15 Unknown15` — deprecated (`MessageID.cs:38-39`), no body; the
    /// reader ignore group (`MessageBuffer.cs:4643-4650`).
    Unknown15,
    /// `25 Unused25` — deprecated (`MessageID.cs:59-60`), no body; the same
    /// reader ignore group.
    Unused25,
    /// `26 Unused26` — deprecated (`MessageID.cs:62-63`), no body; the same
    /// reader ignore group.
    Unused26,
    /// `44 Unknown44` — deprecated (`MessageID.cs:99-100`), no body; the same
    /// reader ignore group.
    Unknown44,
    /// `67 Unknown67` (`MessageID.cs:147`), no body; the same reader ignore
    /// group.
    Unknown67,
    /// `83 Unused83` — deprecated (`MessageID.cs:179-180`), no body; the same
    /// reader ignore group.
    Unused83,
    /// `93 SocialHandshake` (`MessageID.cs:200`), no body; the same reader
    /// ignore group (accept-gate-whitelisted pre-spawn, `MessageBuffer.cs:165`).
    SocialHandshake,
}

/// Server→client messages, mirroring [`C2s`]'s families.
#[derive(Clone, Debug)]
pub enum S2c {
    /// `2 Disconnect` — the kick reason as a `NetworkText`: a literal string
    /// (mode 0) or a localization key (mode 2, `NetworkText.FromKey`, what the
    /// C# `Netplay.KickClient` / `BootPlayer` paths send; `Netplay.cs:261`,
    /// `:277-278`).
    Disconnect(DisconnectReason),
    /// `37 PasswordRequest` — no body.
    PasswordRequest,
    /// `3 PlayerId` — the assigned slot id.
    PlayerId {
        player_id: u8,
    },
    /// `4 PlayerInfo` — another peer's identity.
    PlayerInfo(PlayerInfo),
    /// `5 PlayerInventory` — one slot of another peer's inventory.
    Inventory {
        player_id: u8,
        slot: i16,
        item: NetItem,
    },
    /// `7 WorldInfo` — the world header.
    WorldInfo(Box<WorldInfo>),
    /// `9 Status` — the load progress (`max` is the message count expected,
    /// the client counts received messages — `MessageBuffer.cs:143-146`).
    /// `flags` is the trailing `BitsByte` the server writes from its `number2`
    /// (`NetMessage.cs:422-426`): bit 0 `HideStatusTextPercent`, bit 1
    /// `StatusTextHasShadows` (`MessageBuffer.cs:929-933`, `RemoteServer.cs:31-33`).
    Status {
        text: String,
        max: i32,
        flags: u8,
    },
    /// `49 InitialSpawn` - the server's "spawn in now", no body
    /// (`MessageBuffer.cs:874`/`:2447-2453`).
    InitialSpawn,
    /// `14 PlayerActive` — another peer's presence.
    PlayerActive {
        player_id: u8,
        active: bool,
    },
    /// `12 PlayerSpawn` — a peer spawned in (`NetMessage.cs:433-445`; the
    /// host relays it once the slot is in-world, `MessageBuffer.cs:936`/`:948`).
    PlayerSpawn(PlayerSpawn),
    /// `16 PlayerHP` — another peer's health.
    PlayerHp {
        player_id: u8,
        hp: i16,
        max_hp: i16,
    },
    /// `154 Ping` - the server's echo back to the prober
    /// (`MessageBuffer.cs:4525-4534`), no body.
    Ping,
    /// `132 PlayLegacySound` - a peer's positional sound
    /// (`MessageBuffer.cs:4134-4146`). L7-9.
    PlayLegacySound(PlayLegacySound),
    /// `97 AchievementNPCKilled` — the host's per-player kill credit
    /// (`MessageBuffer.cs:3558-3563`): one `(short)npcNetId`.
    NpcKilled { npc: i16 },
    /// `98 AchievementProgressionEvent` — the host's progression broadcast
    /// (`MessageBuffer.cs:3564-3569`): one `(short)eventID`.
    ProgressionEvent { event_id: i16 },
    /// `32 SyncChestItem` - one chest slot, relayed to the other clients
    /// (`MessageBuffer.cs:1913-1916`).
    ChestItem(ChestItem),
    /// `34 ChestUpdates` - the host's place/destroy result, relayed
    /// (`MessageBuffer.cs:2006-2112`'s `TrySendData(34, …)` arms;
    /// S1-I-1 wave I).
    ChestUpdates(ChestUpdates),
    /// `81 CombatTextInt` - a peer's heal number (`NPC.HealEffect`'s
    /// broadcast, `NPC.cs:77442`; S1-I-1 wave I).
    CombatTextInt(CombatTextInt),
    /// `33 SyncPlayerChest` - the chest a player opened
    /// (`MessageBuffer.cs:1995-2058`; `Player.cs:32885`).
    PlayerChest(PlayerChest),
    /// `47 OpenSignResponse` - a sign's text (`MessageBuffer.cs:2372`,
    /// `:2398`).
    SignData(SignData),
    /// `50 PlayerBuffs` - a player's buff ids (`MessageBuffer.cs:2478`).
    PlayerBuffs(PlayerBuffs),
    /// `54 NPCBuffs` - an NPC's buff pairs (`MessageBuffer.cs:2573`).
    NpcBuffs(NpcBuffs),
    /// `56 UniqueTownNPCInfoSyncRequest` - the host's answer with the town
    /// NPC's given name + variation (`MessageBuffer.cs:2617-2623`). W4-g49.
    UniqueTownNpcInfo(UniqueTownNpcInfo),
    /// `63 SyncTilePaintOrCoating` — the host's paint relay. W4-g49.
    TilePaint(TilePaint),
    /// `64 SyncWallPaintOrCoating` — the host's paint relay. W4-g49.
    WallPaint(TilePaint),
    /// `65 TeleportEntity` — the host's player/NPC teleport broadcast. W4-g49.
    TeleportEntity(TeleportEntity),
    /// `66 Unknown66` - a peer's Moon Leech heal, relayed by the host. W4-g49.
    HealPlayer(HealPlayer),
    /// `77 TemporaryAnimation` - a temporary tile animation for one client
    /// (`Animation.NewTemporaryAnimation`). W4-g49.
    TemporaryAnimation(TemporaryAnimation),
    /// `78 ReportInvasionProgress` - the invasion/moon/DD2 progress bar
    /// (`Main.ReportInvasionProgress`). W4-g49.
    InvasionProgress(InvasionProgress),
    /// `59 HitSwitch` - the switch a peer tripped, relayed
    /// (`MessageBuffer.cs:2691`).
    HitSwitch(HitSwitch),
    /// `80 SyncPlayerChestIndex` - which chest a player has open
    /// (`MessageBuffer.cs:3308-3318`, `NetMessage.cs:2906`).
    PlayerChestIndex(PlayerChestIndex),
    /// `155 SyncChestSize` - a chest's `maxItems`, the `32` burst's header
    /// (`NetMessage.SendChestContentsTo`, `MessageBuffer.cs:4535-4544`).
    ChestSize(ChestSize),
    /// `69 ChestName` - a renamed chest, the `33` rename's relay
    /// (`MessageBuffer.cs:1977`, `:3059-3078`).
    ChestName(ChestName),
    /// `30 TogglePVP` - a peer's PvP flag, relayed by the host
    /// (`MessageBuffer.cs:1862`).
    TogglePvp(TogglePvp),
    // (`35 PlayerHeal` / `36 SyncPlayerZone` are the W4-d96 variants below —
    // keep-one dedupe at the g48 merge.)
    /// `42 Unknown42` - a peer's mana (`NetMessage.cs:961-965`; the join
    /// bundle's `SyncOnePlayer` push, `:2904`).
    PlayerMana(PlayerMana),
    /// `45 TeamChange` - a peer's team, relayed by the host
    /// (`MessageBuffer.cs:2342`; join push `NetMessage.cs:2903`).
    TeamChange(TeamChange),
    /// `60 Unknown60` - an NPC's household banner, the join bundle's
    /// `SendNPCHousesAndTravelShop` push (`NetMessage.cs:2845`).
    NpcHouse(NpcHouse),
    /// `72 TravelMerchantItems` - the travel shop's stock, sent when the
    /// traveller is housed (`NetMessage.cs:2848-2851`, `:2645-2651`).
    TravelShop(TravelShop),
    /// `74 AnglerQuest` - today's angler quest, the join bundle's
    /// `SendAnglerQuest` push (`NetMessage.cs:2653-2673`).
    AnglerQuest(AnglerQuest),
    /// `126 SyncRevengeMarker` - one coin-loss revenge marker, the join
    /// bundle's `SendAllMarkersToPlayer` push
    /// (`CoinLossRevengeSystem.cs:498-507`).
    RevengeMarker(RevengeMarker),
    /// `135 DeadPlayer` - a peer died: the join bundle sends it when
    /// `statLife <= 0` (`NetMessage.cs:2897-2900`); the client raises
    /// `immuneAlpha` to 255 (`MessageBuffer.cs:4195-4203`).
    DeadPlayer { player_id: u8 },
    /// `140 SetMiscEventValues` - kind 0, the credits roll's remaining time
    /// (`CreditsRollEvent.cs:27-33`, join push `NetMessage.cs:2818`).
    MiscEventValue(MiscEventValue),
    /// `142 SyncProjectileTrackers` - a peer's trackers (join push
    /// `NetMessage.cs:2907`, relay `MessageBuffer.cs:4294`).
    ProjectileTrackers(ProjectileTrackers),
    /// `128 LandGolfBallInCup` - a peer's golf ball landed in a cup, relayed
    /// to everyone but the owner (`MessageBuffer.cs:4067`); the client runs
    /// the cup text/effects (`:4071`, M4-GOLF-1).
    GolfBallInCup(GolfBallInCup),
    /// `110 MassWireOperationPay` - the host's wire/actuator bill for a mass
    /// operation, sent to the billed player only (`Wiring.cs:439-443`); the
    /// client consumes the items when the bill is its own
    /// (`MessageBuffer.cs:3789-3807`).
    MassWireOperationPay(MassWireOperationPay),
    /// `147 SyncLoadout` - a peer's loadout (join push
    /// `NetMessage.cs:2908`, relay `MessageBuffer.cs:4446`).
    SyncLoadout(SyncLoadout),
    /// `131 TamperWithNPC` - the host tames an NPC's immunity (the 485
    /// statue-break 582 spawns, `WorldGen.cs:48373-48376`;
    /// `MessageBuffer.cs:4122-4133`).
    TamperWithNpc(TamperWithNpc),
    /// `136 SyncCavernMonsterType` - the cavern spawn grid, the join push
    /// (`MessageBuffer.cs:870`, read `:4204-4218`).
    CavernMonsterTypes(CavernMonsterTypes),
    /// `153 NPCDebuffDamage` - an NPC's debuff tick damage, host-sent and
    /// relayed (`NPC.cs:91853-91860`, `MessageBuffer.cs:4514-4524`).
    NpcDebuffDamage(NpcDebuffDamage),
    /// `162 DamageNPCAck` - the host's ack of a `28` strike, no body
    /// (`MessageBuffer.cs:1768-1771` sends, `:1819-1824` pops
    /// `NPC.pendingDamages[0]`).
    NpcStrikeAck,
    /// `92 SyncExtraValue` - a town NPC's accumulated coin credit, relayed
    /// by the host (`MessageBuffer.cs:3535-3555`); the client assigns + moneyPings
    /// (`:3543-3546`).
    NpcExtraValue(NpcExtraValue),
    /// `99 MinionRestTargetUpdate` - a peer's minion rest point, relayed
    /// (`MessageBuffer.cs:3580`).
    MinionRestTarget(MinionRestTarget),
    /// `115 MinionAttackTargetUpdate` - a peer's minion attack target,
    /// relayed (`MessageBuffer.cs:3594`).
    MinionAttackTarget(MinionAttackTarget),
    /// `101 UpdateTowerShieldStrengths` - the four tower shields
    /// (`Projectile.cs:72978`, `WorldGen.cs:86689`, join push
    /// `MessageBuffer.cs:869`; client clamps `:3611-3651`).
    TowerShields(TowerShields),
    /// `106 PoofOfSmoke` - a smoke poof at a half-float position
    /// (`Projectile.cs:14746`, `NPC.cs:79887`, `Wiring.cs:826` et al.;
    /// client replays `Utils.PoofOfSmoke`, `MessageBuffer.cs:3742-3751`).
    PoofOfSmoke(PoofOfSmoke),
    /// `100 TeleportNPCThroughPortal` - the portal-gun pulled an NPC
    /// through (`PortalHelper.cs:202`; client teleports style 4 + zeroes
    /// `netOffset`, `MessageBuffer.cs:3598-3610`).
    NpcPortalTeleport(NpcPortalTeleport),
    /// `108 WiredCannonShot` - a wire-fired cannon shot redirected to its
    /// remote owner (`WorldGen.cs:50691`; owner replays
    /// `ShootFromCannon(fromWire: true)`, `MessageBuffer.cs:3758-3773`).
    WiredCannonShot(WiredCannonShot),
    /// `35 PlayerHeal` - a peer's heal effect, relayed by the host
    /// (`MessageBuffer.cs:2172-2175`).
    PlayerHeal(PlayerHeal),
    /// `40 SyncTalkNPC` - a peer's talk NPC, relayed by the host
    /// (`MessageBuffer.cs:2265-2268`).
    TalkNpc(TalkNpc),
    /// `36 SyncPlayerZone` - a peer's zone flags, relayed by the host
    /// (`MessageBuffer.cs:2199`).
    PlayerZone(PlayerZone),
    /// `41 ItemRotationAndAnimation` - a peer's aimed-item rotation,
    /// relayed by the host (`MessageBuffer.cs:2284-2287`).
    ItemAnim(ItemAnim),
    /// `43 ManaEffect` - a peer's mana effect, relayed by the host
    /// (`MessageBuffer.cs:2319-2322`).
    ManaEffect(ManaEffect),
    /// `57 Unknown57` — the world-evil bytes, join push
    /// (`MessageBuffer.cs:867`) + `WorldGen.cs:71173`; client-only reader
    /// (`MessageBuffer.cs:2631-2638`). S2c-only. W4-g49 (from W4-f21).
    WorldEvilBytes(WorldEvilBytes),
    /// `58 InstrumentSound` — a peer's instrument, host relay
    /// (`MessageBuffer.cs:2649`). W4-g49 (from W4-f21).
    InstrumentSound(InstrumentSound),
    /// `76 QuestsCountSync` — a peer's quest/golf counts, host relay
    /// (`MessageBuffer.cs:3178`).
    QuestsCountSync(QuestsCountSync),
    /// `79 PlaceObject` — the host's placement relay
    /// (`SendObjectPlacement`'s `netMode == 2` half,
    /// `NetMessage.cs:2577-2581` + `MessageBuffer.cs:3212`).
    PlaceObject(PlaceObject),
    /// `44 Unknown44` — deprecated (`MessageID.cs:99-100`), no body; the
    /// reader ignore group (`MessageBuffer.cs:4643-4650`).
    Unknown44,
    /// `67 Unknown67` — no body; the same reader ignore group
    /// (`MessageBuffer.cs:4643-4650`).
    Unknown67,
    /// `48 LiquidUpdate` — one tile's liquid, host fan-out
    /// (`NetMessage.sendWater`'s per-section loop, `NetMessage.cs:2785-2796`;
    /// the drained-tile re-push `MessageBuffer.cs:2441`).
    LiquidUpdate(LiquidUpdate),
    /// `52 LockAndUnlock` — the host's unlock/lock relay
    /// (`MessageBuffer.cs:2541`/`:2550`/`:2559`); the reader applies the
    /// same `Chest.Unlock`/`WorldGen.UnlockDoor`/`Chest.Lock` on the client.
    LockAndUnlock(LockAndUnlock),
    /// `119 CombatTextString` - a peer's combat text, the 81 string twin
    /// (`NetMessage.cs:1201-1209`; zero send sites in 1.4.6.2, dead like
    /// 132; W4-g50).
    CombatTextString(CombatTextString),
    /// `84 PlayerStealth` - a peer's stealth value, relayed by the host
    /// (`MessageBuffer.cs:3338-3352`; W4-g50).
    PlayerStealth(PlayerStealth),
    /// `86 TileEntitySharing` - one entity's create/update/removal
    /// (`TileEntity.Write(networkSend: true)`, `NetMessage.cs:1216-1225`;
    /// W4-g50).
    TileEntitySharing(TileEntitySharing),
    /// `88 ItemTweaker` - a world item's inner-stat tweak
    /// (`NetMessage.cs:1245-1300`; the client handler applies the gated
    /// writes to `ItemDrop::inner`, `MessageBuffer.cs:3406-3461`; the codec
    /// is byte-verbatim; W4-g50).
    ItemTweaker(ItemTweaker),
    /// `90 SpawnInstancedItem` - the 21 body, instanced + reserved for the
    /// receiving client (`WorldItem.MakeInstanced`, `WorldItem.cs:321-336`;
    /// `MessageBuffer.cs:1489-1493`; W4-g50).
    SpawnInstancedItem(Box<ItemState>),
    /// `91 SyncEmoteBubble` — a bubble's create/update/removal, host-only
    /// (`EmoteBubble.NewBubble`/`NewBubbleNPC`'s `netMode == 2` sends,
    /// `EmoteBubble.cs:128`, `:147`; the reader is `netMode == 1`-gated,
    /// `MessageBuffer.cs:3396`).
    EmoteBubble(EmoteBubble),
    /// `120 Emoji` — the host reads and ignores it on a client: the C# reader
    /// consumes both bytes in every netMode (`MessageBuffer.cs:4008-4022`) and
    /// only creates the bubble when `Main.netMode == 2`.
    Emoji(Emoji),
    /// `96 TeleportPlayerThroughPortal` — a peer's portal teleport, relayed
    /// by the host (`MessageBuffer.cs:3646-3649`; W4-g50).
    PlayerPortalTeleport(PlayerPortalTeleport),
    /// `102 NebulaLevelupRequest` - a peer's nebula booster pickup, relayed
    /// (`MessageBuffer.cs:3659`; W4-g50).
    NebulaLevelupRequest(NebulaLevelupRequest),
    /// `103 MoonlordHorror` - the Moon Lord countdown statics
    /// (`NetMessage.cs:1383-1386`; `MessageBuffer.cs:3708-3714`; W4-g50).
    MoonlordCountdown(MoonlordCountdown),
    /// `104 ShopOverride` - one open-shop slot's rebuilt item
    /// (`NetMessage.cs:1417-1424`; `MessageBuffer.cs:3811-3831`; W4-g50).
    ShopOverride(ShopOverride),
    /// `107 SmartTextMessage` - a multiline chat line + the sound-12 cue
    /// (`NetMessage.cs:769-774`; `MessageBuffer.cs:3752-3757`; W4-g50).
    SmartText(SmartText),
    /// `112 SpecialFX` - a tree-grow / fairy effect burst
    /// (`NetMessage.cs:1424-1431`; `MessageBuffer.cs:3815-3840`; W4-g50).
    SpecialFx(SpecialFx),
    /// `114 CrystalInvasionWipeAllTheThingsss` - the DD2 entity wipe
    /// (`DD2Event.cs:636`; `MessageBuffer.cs:3855-3860`; W4-g50). No body.
    CrystalInvasionWipe,
    /// `116 CrystalInvasionSendWaitTime` - the wave-break countdown
    /// (`DD2Event.cs:947-950`; `MessageBuffer.cs:3861-3866`; W4-g50).
    CrystalInvasionWait(CrystalInvasionWait),
    /// `117 PlayerHurtV2` - a peer's hurt, relayed by the host
    /// (`MessageBuffer.cs:3882`; W4-g50).
    PlayerHurtV2(PlayerHurtV2),
    /// `118 PlayerDeathV2` - a peer's death, relayed by the host
    /// (`MessageBuffer.cs:3901`; W4-g50).
    PlayerDeathV2(PlayerDeathV2),
    /// `83 Unused83` — deprecated (`MessageID.cs:179-180`), no body; the
    /// reader's ignore group (`MessageBuffer.cs:4643-4650`; W4-g50).
    Unused83,
    /// `85 QuickStackChests` — the host's blocked-chest list answer
    /// (`QuickStacking.WriteBlockedChestList`, `QuickStacking.cs:323-330`;
    /// `MessageBuffer.cs:3267-3270`; W4-g50).
    QuickStackBlocked(QuickStackBlocked),
    /// `94 DevCommands` — a debug-command sync / quickload response
    /// (`DebugOptions.SyncToJoiningPlayer`, `DebugOptions.cs:64-72`;
    /// `MessageBuffer.cs:3556-3611`; W4-g50).
    DevCommands(DevCommands),
    /// `125 SyncTilePicking` — another player's pickaxe hit
    /// (`MessageBuffer.cs:4033-4036` applies it to the local player).
    TilePicking(TilePicking),
    /// `127 RemoveRevengeMarker` - a coin-loss revenge marker is gone
    /// (`CoinLossRevengeSystem.cs:451`, `MessageBuffer.cs:4049-4057`).
    RemoveRevengeMarker(RemoveRevengeMarker),
    /// `134 UpdatePlayerLuckFactors` - a peer's luck factors, relayed by the
    /// host (`MessageBuffer.cs:4191`); the client applies the eight fields +
    /// `RecalculateLuck` (`:4180-4188`).
    UpdatePlayerLuckFactors(UpdatePlayerLuckFactors),
    /// `141 LucyTheAxeMessage` - the host's relay of a talking-axe popup
    /// (`MessageBuffer.cs:4274`; the client CreateFromNet, `:4278`).
    LucyPopup(LucyPopup),
    /// `150 SpectatePlayer` - a peer's spectate target, relayed by the host
    /// on a stop (`MessageBuffer.cs:4484`) or sent from the host's own
    /// `SetOrRequestSpectating` (`Player.cs:17271`); the client applies a
    /// peer's value or its own stop (`:4486-4489`).
    SpectatePlayer(SpectatePlayer),
    /// `158 ExtraSpawnSectionLoaded` — the team-swap respawn: the extra
    /// spawn section is in, `Spawn(TeamSwap)` (`MessageBuffer.cs:4556-4562`,
    /// sent by the `157` tail `:2361`).
    ExtraSpawnLoaded {
        player_id: u8,
    },
    /// `129 FinishedConnectingToServer` — the join arm's "you're in"
    /// notice, bodyless (`MessageBuffer.cs:937`; the client's team
    /// re-push + UI-scale + preparation-state tail `:4075-4085`).
    /// S2c-only. W4-g51 f21.
    FinishedConnecting,
    /// `139 SetCountsAsHostForGameplay` — the join arm's host-authority
    /// flag push (`MessageBuffer.cs:934`; client-only store
    /// `:4230-4237`). S2c-only. W4-g51 f21.
    CountsAsHost(CountsAsHost),
    /// `146 ShimmerActions` — the shimmer FX / coin-luck push
    /// (`WorldItem.cs:1665`/`:1716`; client-only reader
    /// `MessageBuffer.cs:4310-4327`). S2c-only. W4-g51 f21.
    ShimmerAction(ShimmerAction),
    /// `152 ItemUseSound` — a peer's item-use sound, host relay
    /// (`MessageBuffer.cs:4501`). Both directions. W4-g51 f21.
    ItemUseSound { player_id: u8 },
    /// `160 ItemPosition` — a drop's position snap, the section sweep
    /// (`WorldItem.cs:1864`; client-only reader
    /// `MessageBuffer.cs:4571-4578`). S2c-only. W4-g51 f21.
    ItemPosition(ItemPosition),
    /// `121 TEDisplayDollDataSync` — the host's doll relay
    /// (`MessageBuffer.cs:3938`). Both directions. W4-g51.
    DisplayDollSync(DisplayDollSync),
    /// `122 RequestTileEntityInteraction` — the host's anchor relay
    /// (`MessageBuffer.cs:3955`/`:3961`). Both directions. W4-g51.
    TileEntityInteraction(TileEntityInteraction),
    /// `124 TEHatRackItemSync` — the host's hat-rack relay
    /// (`MessageBuffer.cs:4019`). Both directions. W4-g51.
    HatRackItemSync(HatRackItemSync),
    /// `18 SetTime` - the host's clock (`NetMessage.cs:537-542`; the client
    /// applies it at `netMode == 1`, `MessageBuffer.cs:1342-1350`). W4-c27.
    SetTime(SetTime),
    /// `51 MiscDataSync` - the host's misc fan-out (kinds 2/4;
    /// `MessageBuffer.cs:2498`, `:2512`). W4-c27.
    MiscDataSync(MiscDataSync),
    /// `55 AddPlayerBuffPvP` - a PvP debuff aimed at us, sent by the host to
    /// the target alone (`MessageBuffer.cs:2603`). W4-c27.
    PlayerBuffPvp(PlayerBuffPvp),
    /// `62 SyncDodge` - a peer's dodge, relayed by the host
    /// (`MessageBuffer.cs:2905`). W4-c27.
    SyncDodge(SyncDodge),
    /// `82` - a NetModule envelope (see `C2s::NetModule`).
    NetModule {
        module: u16,
        body: Vec<u8>,
    },
    /// `27 Projectile` — one projectile's spawn/update state
    /// (`NetMessage.cs:780-841`).
    Projectile(Box<ProjectileState>),
    /// `29` — the projectile is gone (`NetMessage.cs`'s case 29; a NaN
    /// position deactivates it silently).
    ProjectileDead {
        key: i32,
        x: f32,
        y: f32,
    },
    /// `28 NPCStrike` — a validated strike, relayed by the host.
    NpcStrike(NpcStrike),
    /// `10 TileBlock` — one section's tile snapshot (the C#'s
    /// `SendSection`, `NetMessage.cs:2697-2712`).
    TileBlock(Box<TileBlock>),
    /// `11 TileFrameSection` — the deprecated re-frame request
    /// (`NetMessage.cs:427-432`; the client runs `WorldGen.SectionTileFrame`,
    /// `MessageBuffer.cs:942-947`). No C# site sends it; codec kept for the
    /// id-table census (S1-I-1 wave B).
    TileFrameSection(TileFrameSection),
    /// `163 ServerInfo` — the host header for a freshly accepted slot
    /// (`NetMessage.cs:1715-1757`, sent right after `Activate`,
    /// `Netplay.cs:255-256`).
    ServerInfo(Box<ServerInfo>),
    /// `164 PlayerPlatformInfo` — a peer's platform account id
    /// (`NetMessage.cs:1759-1779`).
    PlayerPlatformInfo(PlayerPlatformInfo),
    /// `165 CustomServerAck` — the custom-server handshake's 7-bit int
    /// (`NetMessage.cs:1712-1713`). C# `MessageBuffer.cs:4585-4593`:
    /// `case 165: { int number4 = reader.Read7BitEncodedInt(); if (Main.netMode == 1) {
    /// NetMessage.TrySendData(165, -1, -1, null, number4); } break; }` — the
    /// client mirrors the ack back to the host as `C2s::CustomServerAck`,
    /// which the host reads and drops.
    CustomServerAck { ack: u32 },
    /// `15 Unknown15` — deprecated (`MessageID.cs:38-39`), no body; the
    /// reader's ignore group (`MessageBuffer.cs:4643-4650`).
    Unknown15,
    /// `20 SectionRange` — a rectangle of tile changes
    /// (`SendTileSquare`, `NetMessage.cs:2627-2630`).
    SectionRange(Box<SectionRange>),
    // ---- S1-I-1 wave B: the world-sync region (bodies + codecs; the
    // dispatcher arms are S1-I-4) ----
    // `11 TileFrameSection` is the W4-d89 variant above (keep-one dedupe).
    /// `17 TileManipulation` — the host's relay of a client's edit
    /// (`MessageBuffer.cs:1285`).
    TileEdit(TileEdit),
    /// `19 ToggleDoorState` — the host's door/trapdoor/gate relay
    /// (`MessageBuffer.cs:1330`).
    DoorToggle(DoorToggle),
    /// `23 NPCInfo` — one NPC's state (the C#'s per-NPC `SendData(23)`,
    /// `NPC.cs:90613`).
    NpcInfo(Box<NpcInfo>),
    /// `21 ItemDrop` — one drop's state.
    ItemState(Box<ItemState>),
    /// `151` — the item slot is gone (`NetMessage.cs:96-99`'s air rewrite).
    ItemDead {
        slot: i16,
    },
    /// `22 ItemOwner` — the reservation announcement.
    ItemOwner(Box<ItemOwner>),
    // ---- port stand-ins that ride reference bodies (AUDIT a14-n01-3) ----
    /// A peer joined. Framed as `14 PlayerActive` (`active = 1`,
    /// `MessageBuffer.cs:1114-1150`); the name is NOT on this frame — it
    /// already rides `4 PlayerInfo`, which the host pushes on join.
    Joined {
        id: u32,
        name: String,
    },
    /// A peer left. Framed as `14 PlayerActive` with `active = 0`.
    Left {
        id: u32,
    },
    PlayerState(Box<PlayerState>),
    /// The clock push, framed as `18 SetTime` (`MessageBuffer.cs:1342-1350`);
    /// the wire truncates `time` to the C# `(int)Main.time`. Like C#
    /// `NetMessage.cs:537-542` it writes the day flag, the truncated time and
    /// both celestial offsets; the live 10 Hz beat rides `S2c::SetTime`.
    #[allow(dead_code)]
    Time {
        time: f64,
        day: bool,
        sun_mod_y: i16,
        moon_mod_y: i16,
    },
    /// `25 Unused25` — deprecated (`MessageID.cs:59-60`), no body; the
    /// reader's ignore group accepts and drops it
    /// (`MessageBuffer.cs:4643-4650`, shared with 15/26/44/67/83/93).
    Unused25,
    /// `26 Unused26` — deprecated (`MessageID.cs:62-63`), no body; the same
    /// reader ignore group (`MessageBuffer.cs:4643-4650`).
    Unused26,
    /// `39 ReleaseItemOwnership` — the host's release notice to one client
    /// (`WorldItem.cs:264`'s `SendData(39, num, …)`; the reader's
    /// `netMode == 1` arm re-runs `FindOwner(forceAssignToServer: true)`,
    /// `MessageBuffer.cs:2237-2243`).
    ReleaseItemOwnership(ReleaseItemOwnership),
    /// `93 SocialHandshake` — no body; the reader ignore group
    /// (`MessageBuffer.cs:4643-4650`), accept-gate-whitelisted (`:165`).
    SocialHandshake,
    /// The host's edit relay — the same `17`/`63`/`64` split as
    /// [`C2s::Edit`] (AUDIT a14-n01-3).
    Edit {
        x: i32,
        y: i32,
        kind: u8,
        tile: u16,
        /// `num153` — the `17` body's trailing style byte (`MessageBuffer.cs:1177`).
        style: u8,
    },
}

impl C2s {
    #[deny(unreachable_patterns)]
    pub fn msg_id(&self) -> u8 {
        match self {
            Self::Connect(_) => id::CONNECT,
            Self::Password(_) => id::PASSWORD,
            Self::PlayerInfo(_) => id::PLAYER_INFO,
            Self::Inventory { .. } => id::PLAYER_INVENTORY,
            Self::WorldRequest => id::WORLD_REQUEST,
            Self::SpawnRequest(_) => id::SPAWN_REQUEST,
            Self::PlayerSpawn(_) => id::PLAYER_SPAWN,
            Self::PlayerActive { .. } => id::PLAYER_ACTIVE,
            Self::PlayerHp { .. } => id::PLAYER_HP,
            Self::PlayerState(_) => id::PLAYER_STATE,
            Self::NetModule { .. } => id::NET_MODULE,
            Self::NpcStrike(_) => id::NPC_STRIKE,
            Self::CatchNpc { .. } => id::CATCH_NPC,
            Self::ReleaseNpc { .. } => id::RELEASE_NPC,
            Self::Projectile(_) => id::PROJECTILE,
            Self::ProjectileDead { .. } => id::PROJECTILE_DEAD,
            Self::MurderPortal { .. } => id::MURDER_PORTAL,
            Self::GolfBallInCup(_) => id::GOLF_BALL_IN_CUP,
            Self::MassWireOperation(_) => id::MASS_WIRE_OPERATION,
            Self::Ping => id::PING,
            Self::PlayLegacySound(_) => id::PLAY_LEGACY_SOUND,
            Self::ChestOpenRequest(_) => id::CHEST_OPEN_REQUEST,
            Self::ChestItem(_) => id::CHEST_ITEM,
            Self::ChestUpdates(_) => id::CHEST_UPDATES,
            Self::SignRequest(_) => id::SIGN_REQUEST,
            Self::SignData(_) => id::SIGN_DATA,
            Self::HitSwitch(_) => id::HIT_SWITCH,
            Self::AddNpcBuff(_) => id::ADD_NPC_BUFF,
            Self::UniqueTownNpcInfo(_) => id::UNIQUE_TOWN_NPC_INFO,
            Self::SpawnBossEvent(_) => id::SPAWN_BOSS_EVENT,
            Self::TilePaint(_) => id::TILE_PAINT,
            Self::WallPaint(_) => id::WALL_PAINT,
            Self::TeleportEntity(_) => id::TELEPORT_ENTITY,
            Self::HealPlayer(_) => id::HEAL_PLAYER,
            Self::ClientUuid(_) => id::CLIENT_UUID,
            Self::RequestTeleport(_) => id::REQUEST_TELEPORT,
            Self::AnglerQuestFinished => id::ANGLER_QUEST_FINISHED,
            Self::PlayerChest(_) => id::PLAYER_CHEST,
            Self::PlayerBuffs(_) => id::PLAYER_BUFFS,
            Self::TogglePvp(_) => id::TOGGLE_PVP,
            Self::PlayerMana(_) => id::PLAYER_MANA,
            Self::TeamChange(_) => id::TEAM_CHANGE,
            Self::TeamChangeFromUi(_) => id::TEAM_CHANGE_FROM_UI,
            Self::NpcHouse(_) => id::NPC_HOUSE,
            Self::ProjectileTrackers(_) => id::PROJECTILE_TRACKERS,
            Self::SyncLoadout(_) => id::SYNC_LOADOUT,
            Self::FishOutNpc(_) => id::FISH_OUT_NPC,
            Self::NpcBuffRemovalRequest(_) => id::NPC_BUFF_REMOVAL_REQUEST,
            Self::NpcExtraValue(_) => id::NPC_EXTRA_VALUE,
            Self::TileEdit(_) => id::TILE_EDIT,
            Self::DoorToggle(_) => id::DOOR_TOGGLE,
            Self::TilePicking(_) => id::TILE_PICKING,

            Self::SectionRequest { .. } => id::SECTION_REQUEST,

            Self::MinionRestTarget(_) => id::MINION_REST_TARGET,
            Self::MinionAttackTarget(_) => id::MINION_ATTACK_TARGET,
            Self::PlayerHeal(_) => id::PLAYER_HEAL,
            Self::TalkNpc(_) => id::TALK_NPC,
            Self::PlayerZone(_) => id::PLAYER_ZONE,
            Self::ItemAnim(_) => id::ITEM_ANIM,
            Self::ManaEffect(_) => id::MANA_EFFECT,
            Self::InstrumentSound(_) => id::INSTRUMENT_SOUND,
            Self::QuestsCountSync(_) => id::QUESTS_COUNT_SYNC,
            Self::PlaceObject(_) => id::PLACE_OBJECT,
            Self::LiquidUpdate(_) => id::LIQUID_UPDATE,
            Self::LockAndUnlock(_) => id::LOCK_AND_UNLOCK,
            Self::PlayerStealth(_) => id::PLAYER_STEALTH,
            Self::TileEntityPlacement(_) => id::TILE_ENTITY_PLACEMENT,
            Self::ItemFrameTryPlacing(_) => id::ITEM_FRAME_TRY_PLACING,
            Self::PlayerPortalTeleport(_) => id::TELEPORT_PLAYER_PORTAL,
            Self::NebulaLevelupRequest(_) => id::NEBULA_LEVELUP_REQUEST,
            Self::GemLockToggle(_) => id::GEM_LOCK_TOGGLE,
            Self::ToggleParty => id::TOGGLE_PARTY,
            Self::CrystalInvasionStart(_) => id::CRYSTAL_INVASION_START,
            Self::PlayerHurtV2(_) => id::PLAYER_HURT_V2,
            Self::PlayerDeathV2(_) => id::PLAYER_DEATH_V2,
            Self::Emoji(_) => id::EMOJI,
            Self::QuickStackRequest(_) => id::QUICK_STACK_CHESTS,
            Self::DevCommands(_) => id::DEV_COMMANDS,
            Self::UpdatePlayerLuckFactors(_) => id::UPDATE_PLAYER_LUCK_FACTORS,
            Self::MiscEventValue(_) => id::MISC_EVENT_VALUES,
            Self::LucyPopup(_) => id::LUCY_POPUP,
            Self::CrystalInvasionSkip => id::CRYSTAL_INVASION_SKIP,
            Self::SpectatePlayer(_) => id::SPECTATE_PLAYER,
            Self::ClientSyncedInventory => id::CLIENT_SYNCED_INVENTORY,
            Self::ItemUseSound { .. } => id::ITEM_USE_SOUND,
            Self::HostToken(_) => id::HOST_TOKEN,
            Self::DisplayDollSync(_) => id::TE_DISPLAY_DOLL_SYNC,
            Self::TileEntityInteraction(_) => id::TE_INTERACTION_REQUEST,
            Self::WeaponsRackTryPlacing(_) => id::WEAPONS_RACK_TRY_PLACING,
            Self::HatRackItemSync(_) => id::TE_HAT_RACK_ITEM_SYNC,
            Self::FoodPlatterTryPlacing(_) => id::FOOD_PLATTER_TRY_PLACING,
            Self::RequestQuestEffect => id::REQUEST_QUEST_EFFECT,
            Self::DeadCellsJarTryPlacing(_) => id::DEAD_CELLS_JAR_TRY_PLACING,
            Self::LeashedAnchorPlaceItem(_) => id::LEASHED_ANCHOR_PLACE_ITEM,
            Self::ReleaseItemOwnership(_) => id::RELEASE_ITEM_OWNERSHIP,
            Self::MiscDataSync(_) => id::MISC_DATA_SYNC,
            Self::PlayerBuffPvp(_) => id::ADD_PLAYER_BUFF_PVP,
            Self::SyncDodge(_) => id::SYNC_DODGE,
            Self::NpcDebuffDamage(_) => id::NPC_DEBUFF_DAMAGE,
            Self::Unknown15 => id::UNKNOWN_15,
            Self::Unused25 => id::UNUSED_25,
            Self::Unused26 => id::UNUSED_26,
            Self::Unknown44 => id::UNKNOWN_44,
            Self::Unknown67 => id::UNKNOWN_67,
            Self::Unused83 => id::UNUSED_83,
            Self::SocialHandshake => id::SOCIAL_HANDSHAKE,
            // AUDIT a14-n01-3 — the reference ids: the port's edit kinds 0-3
            // are the C# `17` kinds, while 4-7 are its paint/coating pair
            // (`NetMessage.cs:1091-1096`'s `63/64`), so the frame id follows
            // the kind. `Pickup` is the host half of `151`
            // (`MessageBuffer.cs:1589-1603`).
            Self::Edit { kind, .. } => match *kind {
                4 | 6 => id::TILE_PAINT,
                5 | 7 => id::WALL_PAINT,
                _ => id::TILE_EDIT,
            },
            Self::Pickup { .. } => id::ITEM_DEAD,
            Self::PlayerPlatformInfo(_) => id::PLAYER_PLATFORM_INFO,
            Self::CustomServerAck { .. } => id::CUSTOM_SERVER_ACK,
        }
    }
}


/// `msg 102 NebulaLevelupRequest`'s body (`NetMessage.cs:1377-1382`):
/// `(byte)number, (ushort)number2, number3, number4` — the picker, the
/// booster's `buffType` and the picker's centre (`Player.cs:35052` passes
/// `Center.X`/`Center.Y` as the two floats). The host relays verbatim with
/// the sender forced into the id byte (`MessageBuffer.cs:3654-3660`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NebulaLevelupRequest {
    pub player_id: u8,
    /// The booster item's `Item.buffType` — 173 life / 176 mana / 179 damage
    /// (`MessageBuffer.cs:3681-3692`'s dust-kind switch).
    pub buff_type: u16,
    pub x: f32,
    pub y: f32,
}


impl C2s {
    #[deny(unreachable_patterns)]
    pub fn encode(&self) -> Vec<u8> {
        let w = NetWriter::open(self.msg_id());
        let w = match self {
            Self::Connect(v) => w.str(v),
            Self::Password(v) => w.str(v),
            Self::PlayerInfo(pi) => pi.write_to(w),
            // `NetMessage.cs:199-222`: (byte)number leads the slot body; the
            // empty-item canonicalisation is shared with the S2c relay.
            Self::Inventory {
                player_id,
                slot,
                item,
            } => write_synced_inventory(w, *player_id, *slot, item),
            Self::WorldRequest => w,
            Self::Ping => w,
            Self::PlayLegacySound(s) => s.write_to(w),
            Self::ChestOpenRequest(c) => w.i16(c.x).i16(c.y),
            Self::ChestItem(c) => w
                .i16(c.chest)
                .u8(c.slot)
                .i16(c.stack)
                .u8(c.prefix)
                .i16(c.kind),
            // `NetMessage.cs:913-927` — the client branch writes the literal
            // `0` short (`:926`); the host's `number5` relay rides S2c.
            Self::ChestUpdates(c) => w.u8(c.action).i16(c.x).i16(c.y).i16(c.style).i16(0),
            Self::SignRequest(s) => w.i16(s.x).i16(s.y),
            Self::SignData(s) => w
                .i16(s.sign)
                .i16(s.x)
                .i16(s.y)
                .str(&s.text)
                .u8(s.sender)
                .u8(s.flags),
            Self::PlayerChest(c) => {
                // `NetMessage.cs:887-920`: the length byte is normalised —
                // a `>20` (non-255) name is refused as `255`; only `1..=20`
                // writes the text after the byte (`:903-910`).
                let name_len = if c.name_len > 20 { 255 } else { c.name_len };
                let w = w.i16(c.chest).i16(c.x).i16(c.y).u8(name_len);
                if (1..=20).contains(&name_len) {
                    w.str(&c.name)
                } else {
                    w
                }
            }
            Self::PlayerBuffs(b) => {
                let mut w = w.u8(b.player_id);
                // `NetMessage.cs:1000-1008`: only `buffType[l] > 0` entries
                // ride the wire; the `(ushort)0` terminator follows. A zero
                // in `buffs` must not be written (it would terminate early).
                for id in b.buffs.iter().filter(|id| **id > 0) {
                    w = w.u16(*id);
                }
                w.u16(0)
            }
            Self::HitSwitch(h) => w.i16(h.x).i16(h.y),
            Self::AddNpcBuff(a) => w.i16(a.npc).u16(a.buff_type).i16(a.time),
            // `NetMessage.cs:1055-1063`: (short)npc; the name + variation
            // tail rides only `if (Main.netMode == 2)` — the host's answer
            // (`S2c`) — so the client's request is the bare slot.
            Self::UniqueTownNpcInfo(t) => w.i16(t.npc),
            // `NetMessage.cs:1073-1076`: (short)player + (short)event.
            Self::SpawnBossEvent(e) => w.i16(e.player).i16(e.event),
            // `NetMessage.cs:1081-1087`: short x + short y + byte paint +
            // byte coat.
            Self::TilePaint(p) | Self::WallPaint(p) => {
                w.i16(p.x).i16(p.y).u8(p.paint).u8(p.coat)
            }
            // `NetMessage.cs:1098-1118`: BitsByte + (short)entity + the
            // destination floats + (byte)style + the gated (int)extraInfo.
            Self::TeleportEntity(t) => {
                let w = w
                    .bitsbyte(t.flags())
                    .i16(t.entity)
                    .f32(t.x)
                    .f32(t.y)
                    .u8(t.style);
                match t.extra_info {
                    Some(v) if v != 0 => w.i32(v),
                    _ => w,
                }
            }
            // `NetMessage.cs:1120-1123` (case 66): (byte)player + (short)heal.
            Self::HealPlayer(h) => w.u8(h.player_id).i16(h.heal),
            // `NetMessage.cs:1124-1126` (case 68): the UUID string.
            Self::ClientUuid(u) => w.str(&u.uuid),
            // `NetMessage.cs:1142-1144`: (byte)kind.
            Self::RequestTeleport(q) => w.u8(q.kind),
            // No writer arm — bodyless (`MessageBuffer.cs:3154-3163`).
            Self::AnglerQuestFinished => w,
            Self::TogglePvp(t) => w.u8(t.player_id).bool(t.hostile),
            // (35/36 encode at the d96 arms below — keep-one at the g48 merge.)
            Self::PlayerMana(m) => w.u8(m.player_id).i16(m.mana).i16(m.max_mana),
            Self::TeamChange(t) => w.u8(t.player_id).u8(t.team),
            // `NetMessage.cs:970-974` case 45/157 fall-through: identical bytes.
            Self::TeamChangeFromUi(t) => w.u8(t.player_id).u8(t.team),
            Self::NpcHouse(h) => w.i16(h.npc).i16(h.home_x).i16(h.home_y).u8(h.status),
            Self::ProjectileTrackers(t) => w
                .u8(t.player_id)
                .i32(t.piggy_bank.key)
                .i16(t.piggy_bank.kind)
                .i32(t.void_lens.key)
                .i16(t.void_lens.kind),
            Self::SyncLoadout(l) => w.u8(l.player_id).u8(l.loadout).u16(l.hide_accessory),
            // `NetMessage.cs:1558-1562` (case 130): (ushort)x, (ushort)y, (short)type.
            Self::FishOutNpc(f) => w.u16(f.tile_x).u16(f.tile_y).i16(f.npc_type),
            // `NetMessage.cs:1616-1619` (case 137): (short)npc, (ushort)buff type.
            Self::NpcBuffRemovalRequest(q) => w.i16(q.npc).u16(q.buff_type),
            // `NetMessage.cs:1046-1053`: (short)npc; the name + variation
            // ride only the host's answer (the client sends the bare slot).
            // `NetMessage.cs:1321-1326`: (short)npc, (int)value, float x, y.
            Self::NpcExtraValue(e) => w.i16(e.npc).i32(e.value).f32(e.x).f32(e.y),
            // ---- S1-I-1 wave B ----
            // `NetMessage.cs:524-530`: byte kind + short x + short y +
            // short value + byte style.
            Self::TileEdit(t) => w.u8(t.kind).i16(t.x).i16(t.y).i16(t.value).u8(t.style),
            // `NetMessage.cs:537-542`: byte action + short x + short y +
            // byte direction (`number4 == 1f ? 1 : 0`, `NetMessage.cs:540`).
            Self::DoorToggle(d) => w
                .u8(d.action)
                .i16(d.x)
                .i16(d.y)
                .u8(u8::from(d.direction == 1)),
            // `NetMessage.cs:1539-1544` (case 125): byte player + short x + short y +
            // byte damage.
            Self::TilePicking(p) => w.u8(p.player_id).i16(p.x).i16(p.y).u8(p.damage),
            // `NetMessage.cs:970-974` — 157 shares 45's case.

            // `NetMessage.cs:1662-1665`: two `(short)`s (the reader reads
            // them as ushorts, `MessageBuffer.cs:4460` — same bytes).
            Self::SectionRequest {
                section_x,
                section_y,
            } => w.u16(*section_x).u16(*section_y),

            // `NetMessage.cs:1383-1386`: (byte)number + WriteVector2.
            Self::MinionRestTarget(m) => w.u8(m.player_id).f32(m.x).f32(m.y),
            // `NetMessage.cs:1387-1390`: (byte)number + (short)target.
            Self::MinionAttackTarget(m) => w.u8(m.player_id).i16(m.npc),
            // `NetMessage.cs:937-940` (case 35): (byte)number + (short)number2.
            Self::PlayerHeal(h) => w.u8(h.player_id).i16(h.amount),
            // `NetMessage.cs:960-963` (case 40): (byte)number + (short)talkNPC.
            Self::TalkNpc(t) => w.u8(t.player_id).i16(t.npc),
            // `NetMessage.cs:941-952` (case 36): (byte)number + zone1..5 + (byte)townNPCs.
            Self::PlayerZone(z) => w
                .u8(z.player_id)
                .bitsbyte(z.zone1)
                .bitsbyte(z.zone2)
                .bitsbyte(z.zone3)
                .bitsbyte(z.zone4)
                .bitsbyte(z.zone5)
                .u8(z.town_npcs),
            // `NetMessage.cs:964-969` (case 41): (byte)number + itemRotation + (short)itemAnimation.
            Self::ItemAnim(a) => w
                .u8(a.player_id)
                .f32(a.rotation)
                .i16(a.animation)
                .i16(a.animation_max),
            // `NetMessage.cs:975-978` (case 43): (byte)number + (short)number2.
            Self::ManaEffect(m) => w.u8(m.player_id).i16(m.amount),
            // `NetMessage.cs:1059-1062`: (byte)player + raw float pitch.
            Self::InstrumentSound(s) => w.u8(s.player_id).f32(s.pitch),
            // `NetMessage.cs:1149-1153`: (byte)player + two raw ints.
            Self::QuestsCountSync(q) => w
                .u8(q.player_id)
                .i32(q.angler_quests_finished)
                .i32(q.golfer_score),
            // `NetMessage.cs:1166-1174`: two (short)s + (short)type +
            // (short)style + (byte)alt + (sbyte)random + (number7 == 1).
            Self::PlaceObject(p) => w
                .i16(p.x)
                .i16(p.y)
                .i16(p.kind)
                .i16(p.style)
                .u8(p.alternative)
                .i8(p.random)
                .bool(p.direction),
            // `NetMessage.cs:987-995`: two (short)s + liquid + liquidType().
            Self::LiquidUpdate(l) => w.i16(l.x).i16(l.y).u8(l.liquid).u8(l.liquid_type),
            // `NetMessage.cs:1014-1018`: (byte)action + two (short)s; the
            // player id is NOT written.
            Self::LockAndUnlock(l) => w.u8(l.action).i16(l.x).i16(l.y),
            // `NetMessage.cs:1551-1557` (case 128): byte owner + ushort x + ushort y +
            // ushort hits + ushort type (the writer's field order).
            Self::GolfBallInCup(g) => w.u8(g.owner).u16(g.x).u16(g.y).u16(g.hits).u16(g.ball_type),
            // `NetMessage.cs:1528-1532`: (ushort)tile x, (ushort)tile y,
            // (short)npc type.
            // `NetMessage.cs:1555-1567`: the eight luck fields in writer order.
            Self::UpdatePlayerLuckFactors(l) => l.write_to(w),
            // `NetMessage.cs:1583-1586`: (short)npc, (ushort)buff type.
            // `NetMessage.cs:1591-1594`: (byte)kind + (int)number.
            Self::MiscEventValue(v) => w.u8(v.kind).i32(v.value),
            // `NetMessage.cs:1010-1013`: (byte)subject + (byte)kind.
            Self::MiscDataSync(m) => w.u8(m.player_id).u8(m.kind),
            // `NetMessage.cs:1073-1076`: (short)player + (short)event.
            // `NetMessage.cs:1088-1103`: BitsByte + (short)entity + the
            // destination floats + (byte)style + the gated (int)extraInfo.
            // `NetMessage.cs:1142-1144`: (byte)kind.
            // No writer arm — bodyless (`MessageBuffer.cs:3154-3163`).
            // `NetMessage.cs:1391-1400`: (byte)player + (short)color + the
            // destination floats + WriteVector2(the player's live velocity).
            Self::PlayerPortalTeleport(p) => w
                .u8(p.player)
                .i16(p.color_index)
                .f32(p.x)
                .f32(p.y)
                .f32(p.velocity_x)
                .f32(p.velocity_y),
            // `NetMessage.cs:1432-1435`: (short)x + (short)y.
            Self::CrystalInvasionStart(c) => w.i16(c.x).i16(c.y),
            // `NetMessage.cs:1595-1602`: (byte)source + (byte)variation +
            // the velocity floats + (int)x + (int)y.
            Self::LucyPopup(l) => w
                .u8(l.source)
                .u8(l.variation)
                .f32(l.velocity_x)
                .f32(l.velocity_y)
                .i32(l.x)
                .i32(l.y),
            // No writer arm — bodyless (`DD2Event.cs:1790` SendData(143)).
            Self::CrystalInvasionSkip => w,
            // `NetMessage.cs:1639-1642`: (byte)number, (short)number2.
            Self::SpectatePlayer(s) => w.u8(s.player_id).i16(s.target),
            // No writer arm — bodyless (`Main.cs:17700` SendData(138)).
            Self::ClientSyncedInventory => w,
            // `NetMessage.cs:1643-1645`: (byte)player only.
            Self::ItemUseSound { player_id } => w.u8(*player_id),
            // `NetMessage.cs:1673-1675`: a plain string.
            Self::HostToken(t) => w.str(t),
            // `NetMessage.cs:1227-1231`: short x, short y, byte type.
            Self::TileEntityPlacement(p) => w.i16(p.x).i16(p.y).u8(p.kind),
            // `NetMessage.cs:1297-1306` — the TryPlacing body (the 123/133/
            // 149 twins are byte-identical, f21's pin).
            Self::ItemFrameTryPlacing(p) => {
                w.i16(p.x).i16(p.y).i16(p.kind).u8(p.prefix).i16(p.stack)
            }
            // `NetMessage.cs:1458-1474`: (byte)player + int id +
            // (byte)itemIndex + (byte)command + WriteData/WriteDummySync.
            Self::DisplayDollSync(d) => write_doll_sync(d, w),
            // `NetMessage.cs:1475-1478`: int entityId + (byte)player.
            Self::TileEntityInteraction(t) => w.i32(t.entity_id).u8(t.player_id),
            // `NetMessage.cs:1479-1488` — the exact 89 body under id 123.
            Self::WeaponsRackTryPlacing(p) => {
                w.i16(p.x).i16(p.y).i16(p.kind).u8(p.prefix).i16(p.stack)
            }
            // `NetMessage.cs:1489-1508`: (byte)player + int id + the
            // already-folded wire slot + WriteItem (or the air fallback,
            // which is the same 5 bytes as an air TeItem slot).
            Self::HatRackItemSync(h) => h
                .item
                .write_slot(w.u8(h.player_id).i32(h.entity_id).u8(h.wire_slot)),
            // `NetMessage.cs:1545-1554` — the exact 89 body under id 133.
            Self::FoodPlatterTryPlacing(p) => {
                w.i16(p.x).i16(p.y).i16(p.kind).u8(p.prefix).i16(p.stack)
            }
            // No writer case for 144 — `SendData(144)` writes a bare frame.
            Self::RequestQuestEffect => w,
            // `NetMessage.cs:1629-1638` — the exact 89 body under id 149.
            Self::DeadCellsJarTryPlacing(p) => {
                w.i16(p.x).i16(p.y).i16(p.kind).u8(p.prefix).i16(p.stack)
            }
            // `NetMessage.cs:1654-1658`: three (short)s.
            Self::LeashedAnchorPlaceItem(p) => w.i16(p.x).i16(p.y).i16(p.item_type),
            // `NetMessage.cs:1010-1013`: (byte)number + (byte)number2.
            // `NetMessage.cs:1041-1045`: (byte)number + (ushort)number2 +
            // (int)number3.
            Self::PlayerBuffPvp(b) => w.u8(b.player_id).u16(b.buff_type).i32(b.time),
            // `NetMessage.cs:1077-1080`: (byte)number + (byte)number2.
            Self::SyncDodge(d) => w.u8(d.player_id).u8(d.kind),
            // `NetMessage.cs:1197-1204`: (byte)id + the live stealth float.
            Self::PlayerStealth(s) => w.u8(s.player_id).f32(s.stealth),
            // `NetMessage.cs:1377-1382`: (byte)number, (ushort)number2,
            // number3, number4 — the two floats ride raw (`Utils.cs:1376-1380`).
            Self::NebulaLevelupRequest(n) => {
                w.u8(n.player_id).u16(n.buff_type).f32(n.x).f32(n.y)
            }
            // `NetMessage.cs:1439-1446` via `SendPlayerHurt` (`:2598-2605`).
            Self::PlayerHurtV2(h) => h.write_to(w),
            // `NetMessage.cs:1447-1453` via `SendPlayerDeath` (`:2607-2613`).
            Self::PlayerDeathV2(d) => d.write_to(w),
            // `NetMessage.cs:1454-1457`: (byte)number, (byte)number2.
            Self::Emoji(e) => w.u8(e.player_id).u8(e.emote_id),
            // `NetMessage.cs:1555-1567`: the eight luck fields in writer order.
            // `NetMessage.cs:1639-1642`: (byte)number, (short)number2.
            Self::SpawnRequest(s) => w.i32(s.x).i32(s.y).u8(s.team),
            // `NetMessage.cs:433-445`: (byte)number leads the spawn body.
            Self::PlayerSpawn(s) => w
                .u8(s.player_id)
                .i16(s.x)
                .i16(s.y)
                .i32(s.respawn_timer)
                .i16(s.deaths_pve)
                .i16(s.deaths_pvp)
                .u8(s.team)
                .u8(s.spawn_context),
            Self::PlayerActive { player_id, active } => w.u8(*player_id).u8(u8::from(*active)),
            Self::PlayerHp {
                player_id,
                hp,
                max_hp,
            } => w.u8(*player_id).i16(*hp).i16(*max_hp),
            Self::PlayerState(ps) => ps.write_to(w),
            // `NetMessage.cs:1321-1326` — short npc, int value, two floats.
            // `NetMessage.cs:1391-1400` — byte player, short color, dest
            // floats, live-velocity floats.
            // `NetMessage.cs:1383-1386`: (byte)number + WriteVector2.
            // `NetMessage.cs:1387-1390`: (byte)number + (short)target.
            // `NetMessage.cs:1377-1382`: byte picker + ushort buffType + the
            // picker-centre floats.
            // `NetMessage.cs:1395-1399`: short x, short y, bool on.
            Self::GemLockToggle(g) => w.i16(g.x).i16(g.y).bool(g.on),
            // `NetMessage.cs:1442-1448` (case 109) — four (short)s, then the (byte) mode.
            Self::MassWireOperation(m) => w
                .i16(m.start_x)
                .i16(m.start_y)
                .i16(m.end_x)
                .i16(m.end_y)
                .u8(m.tool_mode),
            // `BirthdayParty.cs:154` — no body.
            Self::ToggleParty => w,
            // `NetMessage.cs:1432-1435`: (short)x + (short)y.
            // `NetMessage.cs:1439-1446` via `SendPlayerHurt` (`:2598-2605`).
            // `NetMessage.cs:1447-1453` via `SendPlayerDeath` (`:2607-2613`).
            // `NetMessage.cs:1454-1457`: (byte)number, (byte)number2.
            // `NetMessage.cs:1205-1210` / `QuickStacking.cs:299-306`: int
            // count, the short slot ids, the byte smartStack flag.
            Self::QuickStackRequest(q) => {
                let mut w = w.i32(q.slots.len() as i32);
                for slot in &q.slots {
                    w = w.i16(*slot);
                }
                w.bool(q.smart_stack)
            }
            // `NetMessage.cs:1327-1332`: string command, int number, float
            // number2, float number3.
            Self::DevCommands(d) => w.str(&d.command).i32(d.number).f32(d.number2).f32(d.number3),
            // `NetMessage.cs:948-951`: (short)slot + (number2 != 0f) bool.
            Self::ReleaseItemOwnership(r) => w.i16(r.slot).bool(r.force_assign_to_server),
            // `NetMessage.cs:1759-1779` — the client's platform row.
            Self::PlayerPlatformInfo(p) => p.write_to(w),
            // `NetMessage.cs:1712-1713` — `Write7BitEncodedInt(number)`.
            Self::CustomServerAck { ack } => w.u7(*ack),
            // AUDIT a14-n01-3 — the reference bodies, so the frame parses as
            // its id: `17` is (byte kind, short x, short y, short value,
            // byte style) (`NetMessage.cs:530-536`) and `63/64` is
            // (short x, short y, byte paint, byte coat) (`:1091-1096`).
            Self::Edit { x, y, kind, tile, style } => match *kind {
                // Kinds 4-7 are the port's paint/coat stand-ins for the C#
                // `63/64` pair (`world_sim::editing::apply_edit`'s census).
                4 => w.i16(*x as i16).i16(*y as i16).u8(*tile as u8).u8(0),
                5 => w.i16(*x as i16).i16(*y as i16).u8(*tile as u8).u8(0),
                6 => w.i16(*x as i16).i16(*y as i16).u8(*tile as u8).u8(1),
                7 => w.i16(*x as i16).i16(*y as i16).u8(*tile as u8).u8(1),
                // `17` kinds: `num191` is the tile/wall type for the
                // placements (1/3) and the `fail` flag for the removals
                // (0/2) — `tile` carries `num191` for every kind (1 => fail),
                // `MessageBuffer.cs:1178` `flag23 = num191 == 1`. The
                // trailing byte is `num192` (`:1177`), the placement style
                // (kind 21's `ReplaceTile` style, `Player.cs:40300`).
                0 | 2 => w
                    .u8(*kind)
                    .i16(*x as i16)
                    .i16(*y as i16)
                    .i16(*tile as i16)
                    .u8(*style),
                _ => w
                    .u8(*kind)
                    .i16(*x as i16)
                    .i16(*y as i16)
                    .i16(*tile as i16)
                    .u8(*style),
            },
            // `MessageBuffer.cs:1589-1603`: the request is one `(short)` slot.
            Self::Pickup { drop } => w.i16(*drop as i16),
            // An empty body is a dropped module frame (`module_body`'s
            // oversize drop, `netmodules.rs`): emit no frame at all, matching
            // the C# `NetPacket.ShrinkToFit` throw path where nothing is sent
            // (`NetPacket.cs:41-48`).
            Self::NetModule { module, body } => {
                if body.is_empty() {
                    return Vec::new();
                }
                w.u16(*module).raw(body)
            }
            Self::NpcStrike(st) => st.write_to(w),
            // `NetMessage.cs:1135-1137` — one `(short)` slot.
            Self::CatchNpc { npc } => w.i16(*npc),
            // `NetMessage.cs:1138-1143` — x, y, `(short)` type, `(byte)` style.
            Self::ReleaseNpc { x, y, npc_type, style } => {
                w.i32(*x).i32(*y).i16(*npc_type).u8(*style)
            }
            Self::Projectile(p) => return p.frame(),
            // `NetMessage.cs:852-855` — `number` (the key) +
            // `Vector2(number2, number3)`; the position rides verbatim.
            Self::ProjectileDead { key, x, y } => {
                return NetWriter::open(id::PROJECTILE_DEAD)
                    .i32(*key)
                    .f32(*x)
                    .f32(*y)
                    .finish();
            }
            // `NetMessage.cs:1333-1336` — `(ushort)number + (byte)number2`.
            Self::MurderPortal { owner, form } => w.u16(*owner).u8(*form),
            // `MessageBuffer.cs:4514-4524`: (byte)npc + (short)damage.
            Self::NpcDebuffDamage(d) => w.u8(d.npc).i16(d.damage),
            // `MessageBuffer.cs:4643-4650`: no body; the reader ignore group.
            Self::Unknown15
            | Self::Unused25
            | Self::Unused26
            | Self::Unknown44
            | Self::Unknown67
            | Self::Unused83
            | Self::SocialHandshake => w,
            // `NetMessage.cs:1442-1448` (case 109) — four (short)s, then the (byte) mode.
        };
        w.finish()
    }

    /// Decodes the body after `msg_id` was consumed. `None` = malformed.
    #[deny(unreachable_patterns)]
    pub fn decode(msg_id: u8, r: &mut NetReader) -> Option<Self> {
        Some(match msg_id {
            id::CONNECT => Self::Connect(r.str()?),
            id::PASSWORD => Self::Password(r.str()?),
            id::PLAYER_INFO => Self::PlayerInfo(PlayerInfo::read_from(r)?),
            id::PLAYER_INVENTORY => {
                // `MessageBuffer.cs:401-406`: the id byte leads the body.
                let player_id = r.u8()?;
                let slot = r.i16()?;
                let stack = r.i16()?;
                let prefix = r.u8()?;
                let kind = r.i16()?;
                let flags = r.bitsbyte()?;
                Self::Inventory {
                    player_id,
                    slot,
                    item: NetItem {
                        kind,
                        // `MessageBuffer.cs:403`: the reader stores the raw
                        // short; the C# floors `num11 < 0` on the writer only
                        // (`NetMessage.cs:208-213`).
                        stack,
                        prefix,
                        favorited: flags.get(0),
                        blocked: flags.get(1),
                    },
                }
            }
            id::WORLD_REQUEST => Self::WorldRequest,
            id::PING => Self::Ping,
            id::PLAY_LEGACY_SOUND => Self::PlayLegacySound(PlayLegacySound::read_from(r)?),
            id::CHEST_OPEN_REQUEST => Self::ChestOpenRequest(ChestOpenRequest {
                x: r.i16()?,
                y: r.i16()?,
            }),
            id::CHEST_ITEM => Self::ChestItem(ChestItem {
                chest: r.i16()?,
                slot: r.u8()?,
                stack: r.i16()?,
                prefix: r.u8()?,
                kind: r.i16()?,
            }),
            // `MessageBuffer.cs:2059-2075` (case 34) — the host reads the fifth short
            // then zeroes it; the client's send wrote 0 anyway.
            id::CHEST_UPDATES => Self::ChestUpdates(ChestUpdates {
                action: r.u8()?,
                x: r.i16()?,
                y: r.i16()?,
                style: r.i16()?,
                chest: {
                    let _ = r.i16()?;
                    0
                },
            }),
            id::SIGN_REQUEST => Self::SignRequest(SignRequest {
                x: r.i16()?,
                y: r.i16()?,
            }),
            id::SIGN_DATA => Self::SignData(read_sign_data(r)?),
            id::PLAYER_CHEST => Self::PlayerChest(read_player_chest(r)?),
            id::PLAYER_BUFFS => Self::PlayerBuffs(PlayerBuffs {
                player_id: r.u8()?,
                buffs: read_terminated_u16(r)?,
            }),
            id::HIT_SWITCH => Self::HitSwitch(HitSwitch {
                x: r.i16()?,
                y: r.i16()?,
            }),
            id::ADD_NPC_BUFF => Self::AddNpcBuff(AddNpcBuff {
                npc: r.i16()?,
                buff_type: r.u16()?,
                time: r.i16()?,
            }),
            // `MessageBuffer.cs:2614`: the host reads ONLY the (short) slot —
            // the request is bodyless past it (`NPC.cs:90564`).
            id::UNIQUE_TOWN_NPC_INFO => Self::UniqueTownNpcInfo(UniqueTownNpcInfo {
                npc: r.i16()?,
                info: None,
            }),
            // `MessageBuffer.cs:2742-2743`: (short)player + (short)event.
            id::SPAWN_BOSS_EVENT => Self::SpawnBossEvent(SpawnBossEvent {
                player: r.i16()?,
                event: r.i16()?,
            }),
            // `MessageBuffer.cs:2911-2914` / `:2931-2934`: short, short,
            // byte, byte.
            id::TILE_PAINT | id::WALL_PAINT => {
                let p = TilePaint {
                    x: r.i16()?,
                    y: r.i16()?,
                    paint: r.u8()?,
                    coat: r.u8()?,
                };
                if msg_id == id::TILE_PAINT {
                    Self::TilePaint(p)
                } else {
                    Self::WallPaint(p)
                }
            }
            // `MessageBuffer.cs:3031-3066`: BitsByte + entity + Vector2 +
            // style + gated extraInfo.
            id::TELEPORT_ENTITY => Self::TeleportEntity(read_teleport_entity(r)?),
            // `MessageBuffer.cs:3120-3121` (case 66): (byte)player + (short)heal.
            id::HEAL_PLAYER => Self::HealPlayer(HealPlayer {
                player_id: r.u8()?,
                heal: r.i16()?,
            }),
            // `MessageBuffer.cs:3057`: the UUID string.
            id::CLIENT_UUID => Self::ClientUuid(ClientUuid { uuid: r.str()? }),
            // `MessageBuffer.cs:3128`: (byte)kind.
            id::REQUEST_TELEPORT => Self::RequestTeleport(RequestTeleport { kind: r.u8()? }),
            // `MessageBuffer.cs:3154-3163`: no body.
            id::ANGLER_QUEST_FINISHED => Self::AnglerQuestFinished,
            id::TOGGLE_PVP => Self::TogglePvp(TogglePvp {
                player_id: r.u8()?,
                hostile: r.bool()?,
            }),
            // (35/36 decode at the d96 arms below — keep-one at the g48 merge.)
            id::PLAYER_MANA => Self::PlayerMana(PlayerMana {
                player_id: r.u8()?,
                mana: r.i16()?,
                max_mana: r.i16()?,
            }),
            id::TEAM_CHANGE => Self::TeamChange(TeamChange {
                player_id: r.u8()?,
                team: r.u8()?,
            }),
            id::TEAM_CHANGE_FROM_UI => Self::TeamChangeFromUi(TeamChange {
                player_id: r.u8()?,
                team: r.u8()?,
            }),
            id::NPC_HOUSE => Self::NpcHouse(NpcHouse {
                npc: r.i16()?,
                home_x: r.i16()?,
                home_y: r.i16()?,
                status: r.u8()?,
            }),
            id::PROJECTILE_TRACKERS => Self::ProjectileTrackers(ProjectileTrackers {
                player_id: r.u8()?,
                piggy_bank: TrackedProjectileRef {
                    key: r.i32()?,
                    kind: r.i16()?,
                },
                void_lens: TrackedProjectileRef {
                    key: r.i32()?,
                    kind: r.i16()?,
                },
            }),
            id::SYNC_LOADOUT => Self::SyncLoadout(SyncLoadout {
                player_id: r.u8()?,
                loadout: r.u8()?,
                hide_accessory: r.u16()?,
            }),
            // `MessageBuffer.cs:3654-3656`: (byte)id, (ushort)buffType,
            // ReadVector2 (two raw floats, `Utils.cs:1392-1395`).
            id::NEBULA_LEVELUP_REQUEST => Self::NebulaLevelupRequest(NebulaLevelupRequest {
                player_id: r.u8()?,
                buff_type: r.u16()?,
                x: r.f32()?,
                y: r.f32()?,
            }),
            // `MessageBuffer.cs:3869-3878`: the direction byte minus 1, the
            // crit/pvp BitsByte, the sbyte cooldown counter.
            id::PLAYER_HURT_V2 => Self::PlayerHurtV2(PlayerHurtV2::read_from(r)?),
            // `MessageBuffer.cs:3889-3897`: the direction byte minus 1, the
            // pvp-only BitsByte — no cooldown sbyte follows.
            id::PLAYER_DEATH_V2 => Self::PlayerDeathV2(PlayerDeathV2::read_from(r)?),
            // `MessageBuffer.cs:3907-3912`: (byte)player, (byte)emoteId; the
            // `0 <= id < EmoteID.Count` gate is the host arm's, not the codec's.
            id::EMOJI => Self::Emoji(Emoji {
                player_id: r.u8()?,
                emote_id: r.u8()?,
            }),
            // `MessageBuffer.cs:4272-4280`: the eight luck fields in reader
            // order; the host's forced whoAmI override (`:4175-4178`) is the
            // dispatcher's, not the codec's.
            id::UPDATE_PLAYER_LUCK_FACTORS => {
                Self::UpdatePlayerLuckFactors(UpdatePlayerLuckFactors::read_from(r)?)
            }
            // `MessageBuffer.cs:4363-4368`: (byte)player, (short)target.
            id::SPECTATE_PLAYER => Self::SpectatePlayer(SpectatePlayer {
                player_id: r.u8()?,
                target: r.i16()?,
            }),
            id::MISC_DATA_SYNC => Self::MiscDataSync(MiscDataSync {
                player_id: r.u8()?,
                kind: r.u8()?,
            }),
            id::TELEPORT_PLAYER_PORTAL => Self::PlayerPortalTeleport(PlayerPortalTeleport {
                player: r.u8()?,
                color_index: r.i16()?,
                x: r.f32()?,
                y: r.f32()?,
                velocity_x: r.f32()?,
                velocity_y: r.f32()?,
            }),
            id::CRYSTAL_INVASION_START => Self::CrystalInvasionStart(CrystalInvasionStart {
                x: r.i16()?,
                y: r.i16()?,
            }),
            id::LUCY_POPUP => Self::LucyPopup(LucyPopup {
                source: r.u8()?,
                variation: r.u8()?,
                velocity_x: r.f32()?,
                velocity_y: r.f32()?,
                x: r.i32()?,
                y: r.i32()?,
            }),
            id::CRYSTAL_INVASION_SKIP => Self::CrystalInvasionSkip,
            // `MessageBuffer.cs:4195-4197` (case 130): (ushort)x, (ushort)y, (short)type.
            id::FISH_OUT_NPC => Self::FishOutNpc(FishOutNpc {
                tile_x: r.u16()?,
                tile_y: r.u16()?,
                npc_type: r.i16()?,
            }),
            // `MessageBuffer.cs:4328-4329` (case 137): (short)npc, (ushort)buff type.
            id::NPC_BUFF_REMOVAL_REQUEST => Self::NpcBuffRemovalRequest(NpcBuffRemovalRequest {
                npc: r.i16()?,
                buff_type: r.u16()?,
            }),
            // `MessageBuffer.cs:2614`: the host reads ONLY the (short) slot —
            // the request is bodyless past it (`NPC.cs:90564`).
            // `MessageBuffer.cs:3444-3447`: (short)npc, (int)value, two
            // ReadSingles (the writer's number3/number4 are floats).
            id::NPC_EXTRA_VALUE => Self::NpcExtraValue(NpcExtraValue {
                npc: r.i16()?,
                value: r.i32()?,
                x: r.f32()?,
                y: r.f32()?,
            }),
            // ---- S1-I-1 wave B ----
            // `MessageBuffer.cs:1121-1125`: byte, short, short, short, byte.
            id::TILE_EDIT => Self::TileEdit(TileEdit {
                kind: r.u8()?,
                x: r.i16()?,
                y: r.i16()?,
                value: r.i16()?,
                style: r.u8()?,
            }),
            // `MessageBuffer.cs:1351-1358`: action, x and y are read for
            // every `19` frame; the 4th byte (`direction`) is read only
            // inside `WorldGen.InWorld(x, y, 3)`. The writer nevertheless
            // always emits it (`NetMessage.cs:543-548`), and the codec has
            // no world for `InWorld`, so the wire byte is always consumed
            // here; the `InWorld` gate lives in the apply layer (`net_apply`
            // `host_door_toggle`/`client_door_toggle`). Deliberate deviation
            // (AUDIT 18/a18-213): only a truncated 3-byte frame with an
            // out-of-world tile (impossible from the C# writer) is dropped
            // here where the C# would skip the byte and its switch.
            id::DOOR_TOGGLE => Self::DoorToggle(DoorToggle {
                action: r.u8()?,
                x: r.i16()?,
                y: r.i16()?,
                direction: r.u8()?,
            }),
            // `MessageBuffer.cs:4025-4028`: byte, short, short, byte.
            id::TILE_PICKING => Self::TilePicking(TilePicking {
                player_id: r.u8()?,
                x: r.i16()?,
                y: r.i16()?,
                damage: r.u8()?,
            }),
            // `MessageBuffer.cs:2325-2333` — 157's canonical variant
            // (`TeamChangeFromUI`, `MessageID.cs:328`); `TeamChangeUi` is the
            // duplicate port alias and has no decode arm (one id, one variant).
            // `MessageBuffer.cs:4460`: two ReadUInt16 (the writer wrote
            // shorts — the non-negative section indices are the same bytes).
            id::SECTION_REQUEST => Self::SectionRequest {
                section_x: r.u16()?,
                section_y: r.u16()?,
            },

            id::MINION_REST_TARGET => Self::MinionRestTarget(MinionRestTarget {
                player_id: r.u8()?,
                x: r.f32()?,
                y: r.f32()?,
            }),
            id::MINION_ATTACK_TARGET => Self::MinionAttackTarget(MinionAttackTarget {
                player_id: r.u8()?,
                npc: r.i16()?,
            }),
            // `MessageBuffer.cs:3056-3058`: ReadString, then dropped.
            // `MessageBuffer.cs:2162-2167`: (byte)id + (short)amount.
            id::PLAYER_HEAL => Self::PlayerHeal(PlayerHeal {
                player_id: r.u8()?,
                amount: r.i16()?,
            }),
            // `MessageBuffer.cs:2258-2263`: (byte)id + (short)talkNPC.
            id::TALK_NPC => Self::TalkNpc(TalkNpc {
                player_id: r.u8()?,
                npc: r.i16()?,
            }),
            // `MessageBuffer.cs:2180-2192`: (byte)id + zone1..5 + townNPCs.
            id::PLAYER_ZONE => Self::PlayerZone(PlayerZone {
                player_id: r.u8()?,
                zone1: r.bitsbyte()?,
                zone2: r.bitsbyte()?,
                zone3: r.bitsbyte()?,
                zone4: r.bitsbyte()?,
                zone5: r.bitsbyte()?,
                town_npcs: r.u8()?,
            }),
            // `MessageBuffer.cs:2344-2354`: (byte)id + float + (short) + (short).
            id::ITEM_ANIM => Self::ItemAnim(ItemAnim {
                player_id: r.u8()?,
                rotation: r.f32()?,
                animation: r.i16()?,
                animation_max: r.i16()?,
            }),
            // `MessageBuffer.cs:2309-2314`: (byte)id + (short)amount.
            id::MANA_EFFECT => Self::ManaEffect(ManaEffect {
                player_id: r.u8()?,
                amount: r.i16()?,
            }),
            // `MessageBuffer.cs:2641-2646`: ReadByte + ReadSingle (the id
            // force to the sender is the apply arm's, not the codec's).
            id::INSTRUMENT_SOUND => Self::InstrumentSound(InstrumentSound {
                player_id: r.u8()?,
                pitch: r.f32()?,
            }),
            // `MessageBuffer.cs:3250-3262` (case 76): ReadByte + two ReadInt32.
            id::QUESTS_COUNT_SYNC => Self::QuestsCountSync(QuestsCountSync {
                player_id: r.u8()?,
                angler_quests_finished: r.i32()?,
                golfer_score: r.i32()?,
            }),
            // `MessageBuffer.cs:3194-3200`: two ReadInt16 + ReadInt16 type +
            // ReadInt16 style + ReadByte alt + ReadSByte random + ReadBoolean
            // (mapped to direction 1/-1 by the apply arm).
            id::PLACE_OBJECT => Self::PlaceObject(PlaceObject {
                x: r.i16()?,
                y: r.i16()?,
                kind: r.i16()?,
                style: r.i16()?,
                alternative: r.u8()?,
                random: r.i8()?,
                direction: r.bool()?,
            }),
            // `MessageBuffer.cs:2482-2487` (case 48): two ReadInt16 + two ReadByte.
            id::LIQUID_UPDATE => Self::LiquidUpdate(LiquidUpdate {
                x: r.i16()?,
                y: r.i16()?,
                liquid: r.u8()?,
                liquid_type: r.u8()?,
            }),
            // `MessageBuffer.cs:2533-2535`: ReadByte + two ReadInt16.
            id::LOCK_AND_UNLOCK => Self::LockAndUnlock(LockAndUnlock {
                action: r.u8()?,
                x: r.i16()?,
                y: r.i16()?,
            }),
            // `MessageBuffer.cs:4060-4064`: owner, x, y, hits, type.
            id::GOLF_BALL_IN_CUP => Self::GolfBallInCup(GolfBallInCup {
                owner: r.u8()?,
                x: r.u16()?,
                y: r.u16()?,
                hits: r.u16()?,
                ball_type: r.u16()?,
            }),
            // `MessageBuffer.cs:4195-4197` (case 130): (ushort)x, (ushort)y, (short)type.
            // `MessageBuffer.cs:4272-4280` (case 134): the eight luck fields.
            // `MessageBuffer.cs:4328-4329` (case 137): (short)npc, (ushort)buff type.
            // `MessageBuffer.cs:4346-4347` (case 140): (byte)kind + (int)value.
            id::MISC_EVENT_VALUES => Self::MiscEventValue(MiscEventValue {
                kind: r.u8()?,
                value: r.i32()?,
            }),
            // `MessageBuffer.cs:4267-4271`: source, variation, velocity
            // floats, then the position ints.
            // `MessageBuffer.cs:4298-4303`: no body.
            // `MessageBuffer.cs:4363-4368`: (byte)player, (short)target.
            id::SPAWN_REQUEST => Self::SpawnRequest(SpawnRequest {
                x: r.i32()?,
                y: r.i32()?,
                team: r.u8()?,
            }),
            // No reader case in the C# (the default arm drops it); the port
            // decodes the bare frame so the host arm can no-op explicitly.
            id::CLIENT_SYNCED_INVENTORY => Self::ClientSyncedInventory,
            // `MessageBuffer.cs:4388`: (byte)player.
            id::ITEM_USE_SOUND => Self::ItemUseSound {
                player_id: r.u8()?,
            },
            // `MessageBuffer.cs:4473`: a plain string.
            id::HOST_TOKEN => Self::HostToken(r.str()?),
            id::PLAYER_PLATFORM_INFO => {
                Self::PlayerPlatformInfo(PlayerPlatformInfo::read_from(r)?)
            }
            // `MessageBuffer.cs:4585-4593`: the host reads the 7-bit ack and drops it.
            id::CUSTOM_SERVER_ACK => Self::CustomServerAck { ack: r.u7()? },
            // `MessageBuffer.cs:3297-3299`: short x, short y, byte type.
            id::TILE_ENTITY_PLACEMENT => Self::TileEntityPlacement(TileEntityPlacement {
                x: r.i16()?,
                y: r.i16()?,
                kind: r.u8()?,
            }),
            // `MessageBuffer.cs:3469-3473` (case 89): two ReadInt16 + ReadInt16 type
            // + ReadByte prefix + ReadInt16 stack.
            id::ITEM_FRAME_TRY_PLACING => Self::ItemFrameTryPlacing(TryPlacingItem {
                x: r.i16()?,
                y: r.i16()?,
                kind: r.i16()?,
                prefix: r.u8()?,
                stack: r.i16()?,
            }),
            // `MessageBuffer.cs:4023-4044` (case 121) — the shared doll read.
            id::TE_DISPLAY_DOLL_SYNC => Self::DisplayDollSync(read_doll_sync(r)?),
            // `MessageBuffer.cs:3944-3945`: ReadInt32 + ReadByte.
            id::TE_INTERACTION_REQUEST => Self::TileEntityInteraction(TileEntityInteraction {
                entity_id: r.i32()?,
                player_id: r.u8()?,
            }),
            // `MessageBuffer.cs:3984-3988` — the exact 89 read under 123.
            id::WEAPONS_RACK_TRY_PLACING => Self::WeaponsRackTryPlacing(TryPlacingItem {
                x: r.i16()?,
                y: r.i16()?,
                kind: r.i16()?,
                prefix: r.u8()?,
                stack: r.i16()?,
            }),
            // `MessageBuffer.cs:3997-4016`: byte + int + byte slot; the
            // dye unfold + the >= 2 refusal are the apply arm's — the
            // codec keeps the wire slot verbatim and reads the 5-byte
            // tail either way (the refusal path reads int+byte, the same
            // width as ReadItem's ushort+ushort+byte).
            id::TE_HAT_RACK_ITEM_SYNC => Self::HatRackItemSync(HatRackItemSync {
                player_id: r.u8()?,
                entity_id: r.i32()?,
                wire_slot: r.u8()?,
                item: TeItem::read_slot(r)?,
            }),
            // `MessageBuffer.cs:4153-4157` — the exact 89 read under 133.
            id::FOOD_PLATTER_TRY_PLACING => Self::FoodPlatterTryPlacing(TryPlacingItem {
                x: r.i16()?,
                y: r.i16()?,
                kind: r.i16()?,
                prefix: r.u8()?,
                stack: r.i16()?,
            }),
            // `MessageBuffer.cs:4304-4309`: the host reads NOTHING.
            id::REQUEST_QUEST_EFFECT => Self::RequestQuestEffect,
            // `MessageBuffer.cs:4350-4354` — the exact 89 read under 149.
            id::DEAD_CELLS_JAR_TRY_PLACING => Self::DeadCellsJarTryPlacing(TryPlacingItem {
                x: r.i16()?,
                y: r.i16()?,
                kind: r.i16()?,
                prefix: r.u8()?,
                stack: r.i16()?,
            }),
            // `MessageBuffer.cs:4548-4549` (case 156): two ReadInt16 (the Point16) +
            // ReadInt16 itemType.
            id::LEASHED_ANCHOR_PLACE_ITEM => Self::LeashedAnchorPlaceItem(LeashedAnchorPlaceItem {
                x: r.i16()?,
                y: r.i16()?,
                item_type: r.i16()?,
            }),
            // `MessageBuffer.cs:2484-2489`: two bytes.
            // `MessageBuffer.cs:2596-2598`: byte + ushort + int.
            id::ADD_PLAYER_BUFF_PVP => Self::PlayerBuffPvp(PlayerBuffPvp {
                player_id: r.u8()?,
                buff_type: r.u16()?,
                time: r.i32()?,
            }),
            // `MessageBuffer.cs:2963-2964` (case 62): two bytes.
            id::SYNC_DODGE => Self::SyncDodge(SyncDodge {
                player_id: r.u8()?,
                kind: r.u8()?,
            }),
            // `MessageBuffer.cs:3248-3253`: byte + float.
            id::PLAYER_STEALTH => Self::PlayerStealth(PlayerStealth {
                player_id: r.u8()?,
                stealth: r.f32()?,
            }),
            // `MessageBuffer.cs:903-919`: the id byte leads the body.
            id::PLAYER_SPAWN => Self::PlayerSpawn(PlayerSpawn {
                player_id: r.u8()?,
                x: r.i16()?,
                y: r.i16()?,
                respawn_timer: r.i32()?,
                deaths_pve: r.i16()?,
                deaths_pvp: r.i16()?,
                team: r.u8()?,
                spawn_context: r.u8()?,
            }),
            // `MessageBuffer.cs:1063-1081`: the active byte is tested `== 1`
            // (`:1070`), anything else deactivates.
            id::PLAYER_ACTIVE => Self::PlayerActive {
                player_id: r.u8()?,
                active: r.u8()? == 1,
            },
            // `MessageBuffer.cs:1097-1111`: (byte)id + (short)statLife +
            // (short)statLifeMax; the read side floors statLifeMax at 20
            // (`:1107-1110`) and derives `dead = statLife <= 0` (`:1111`,
            // the apply arm's job — S1-I-4).
            id::PLAYER_HP => Self::PlayerHp {
                player_id: r.u8()?,
                hp: r.i16()?,
                max_hp: r.i16()?.max(20),
            },
            id::PLAYER_STATE => Self::PlayerState(PlayerState::read_from(r)?),
            // `MessageBuffer.cs:1589-1603`: the host arm of `151` reads one
            // `(short)` slot and clears/relays it — the port's pickup request
            // (AUDIT a14-n01-3). `17`/`63`/`64` already decode above as
            // `TileEdit`/`TilePaint`, so an edit frame reads back as those.
            id::ITEM_DEAD => Self::Pickup {
                // The wire is the C# `(short)` slot; the `u16` hop keeps the
                // round trip exact for the writer's 16-bit truncation.
                drop: (r.i16()? as u16) as u32,
            },
            id::NET_MODULE => Self::NetModule {
                module: r.u16()?,
                body: r.rest()?.to_vec(),
            },
            id::NPC_STRIKE => Self::NpcStrike(NpcStrike::read_from(r)?),
            // `MessageBuffer.cs:3184-3193` (case 70) — one `(short)` slot.
            id::CATCH_NPC => Self::CatchNpc { npc: r.i16()? },
            // `MessageBuffer.cs:3194-3203` (case 71) — x, y, type, style.
            id::RELEASE_NPC => Self::ReleaseNpc {
                x: r.i32()?,
                y: r.i32()?,
                npc_type: r.i16()?,
                style: r.u8()?,
            },
            id::PROJECTILE => Self::Projectile(Box::new(ProjectileState::read_from(r)?)),
            // `MessageBuffer.cs:1827-1828` — the key, then the Vector2.
            id::PROJECTILE_DEAD => Self::ProjectileDead {
                key: r.i32()?,
                x: r.f32()?,
                y: r.f32()?,
            },
            // `MessageBuffer.cs:3614-3615` (case 95) — (ushort) owner + (byte) form.
            id::MURDER_PORTAL => Self::MurderPortal {
                owner: r.u16()?,
                form: r.u8()?,
            },
            // `MessageBuffer.cs:3879-3883` (case 109) — the four shorts + the mode byte.
            id::MASS_WIRE_OPERATION => Self::MassWireOperation(MassWireOperation {
                start_x: r.i16()?,
                start_y: r.i16()?,
                end_x: r.i16()?,
                end_y: r.i16()?,
                tool_mode: r.u8()?,
            }),
            // `MessageBuffer.cs:3444-3447`: (short)npc, (int)value, two
            // ReadSingles (the writer's number3/number4 are floats).
            // `MessageBuffer.cs:3540-3548` — byte player, short color, dest
            // Vector2, live-velocity Vector2.
            // `MessageBuffer.cs:3572-3577` — byte player + ReadVector2.
            // `MessageBuffer.cs:3586-3591` — byte player + (short) target.
            // `MessageBuffer.cs:3654-3656` — byte picker, ushort buffType,
            // the picker-centre Vector2.
            // `MessageBuffer.cs:3739` — short x, short y, bool on.
            id::GEM_LOCK_TOGGLE => Self::GemLockToggle(GemLockToggle {
                x: r.i16()?,
                y: r.i16()?,
                on: r.bool()?,
            }),
            // `MessageBuffer.cs:3809-3814` — no body.
            id::TOGGLE_PARTY => Self::ToggleParty,
            // `MessageBuffer.cs:3843-3844` — (short)x + (short)y.
            // `MessageBuffer.cs:3869-3878`: the direction byte minus 1, the
            // crit/pvp BitsByte, the sbyte cooldown counter.
            // `MessageBuffer.cs:3889-3897`: the direction byte minus 1, the
            // pvp-only BitsByte — no cooldown sbyte follows.
            // `MessageBuffer.cs:3907-3912`: (byte)player, (byte)emoteId; the
            // `0 <= id < EmoteID.Count` gate is the host arm's, not the codec's.
            // `MessageBuffer.cs:3353-3365` (case 85) / `GameContent/QuickStacking.cs:308-321`: int count,
            // the short slot ids, the byte smartStack flag.
            id::QUICK_STACK_CHESTS => {
                let n = r.i32()?;
                // `GameContent/QuickStacking.cs:204,310-323`: `ReadNetInventory` writes
                // `slotsScratch[400]` without a bound, so a count above 400
                // throws `IndexOutOfRangeException` and `NetMessage.cs:2676-2679`
                // drops the frame. Refuse it here (AUDIT 18/a18-231).
                if !(0..=400).contains(&n) {
                    return None;
                }
                let mut slots = Vec::with_capacity(n as usize);
                for _ in 0..n {
                    slots.push(r.i16()?);
                }
                let smart_stack = r.bool()?;
                Self::QuickStackRequest(QuickStackRequest { slots, smart_stack })
            }
            // `MessageBuffer.cs:3465-3468`: string command, int number, float
            // number2, float number3 (the reader consumes all four).
            id::DEV_COMMANDS => Self::DevCommands(DevCommands {
                command: r.str()?,
                number: r.i32()?,
                number2: r.f32()?,
                number3: r.f32()?,
            }),
            // `MessageBuffer.cs:2234-2236`: ReadInt16 + ReadBoolean.
            id::RELEASE_ITEM_OWNERSHIP => Self::ReleaseItemOwnership(ReleaseItemOwnership {
                slot: r.i16()?,
                force_assign_to_server: r.bool()?,
            }),
            // `MessageBuffer.cs:4514-4517`: (byte)npc + (short)damage, read in
            // every netMode (the host applies and relays).
            id::NPC_DEBUFF_DAMAGE => Self::NpcDebuffDamage(NpcDebuffDamage {
                npc: r.u8()?,
                damage: r.i16()?,
            }),
            // `MessageBuffer.cs:4643-4650`: the shared reader ignore group —
            // no body, accepted and dropped on the host.
            id::UNKNOWN_15 => Self::Unknown15,
            id::UNUSED_25 => Self::Unused25,
            id::UNUSED_26 => Self::Unused26,
            id::UNKNOWN_44 => Self::Unknown44,
            id::UNKNOWN_67 => Self::Unknown67,
            id::UNUSED_83 => Self::Unused83,
            id::SOCIAL_HANDSHAKE => Self::SocialHandshake,
            _ => return None,
        })
    }
}
/// The zero-terminated `ushort` run the C# uses for the buff lists
/// (`MessageBuffer.cs:2543-2550`, `:2584-2589`) - it stops at the first 0.
///
/// The C# reads into a fixed `Player.maxBuffs`-sized array, so a 45th id
/// throws inside `GetData` and the frame is dropped; here that becomes
/// `None` (AUDIT a14-g02-9). A run with no terminator before the end of the
/// body is the same bad-packet case.
fn read_terminated_u16(r: &mut NetReader) -> Option<Vec<u16>> {
    let mut out = Vec::new();
    loop {
        let id = r.u16()?;
        if id == 0 {
            return Some(out);
        }
        if out.len() >= crate::buffs::MAX_BUFFS {
            // `Player.buffType[num199]` would index past the array.
            return None;
        }
        out.push(id);
    }
}

/// `65 TeleportEntity` (`MessageBuffer.cs:3031-3066`): the BitsByte first,
/// `(short)` entity, the destination Vector2, `(byte)` style, then the
/// `(int)` extraInfo only when bit 3 is set; kind is reassembled from bits
/// 0/1 (`num82++` / `num82 += 2`). W4-g49 (from W4-d99).
fn read_teleport_entity(r: &mut NetReader) -> Option<TeleportEntity> {
    let flags = r.bitsbyte()?;
    let entity = r.i16()?;
    let x = r.f32()?;
    let y = r.f32()?;
    let style = r.u8()?;
    let mut kind = 0u8;
    if flags.get(0) {
        kind += 1;
    }
    if flags.get(1) {
        kind += 2;
    }
    // `NetMessage.cs:1104`: bit 3 is `number7 != 0`; a wire 0 normalises to
    // `None` so a re-encode emits the same cleared bit and omits the int.
    let extra_info = if flags.get(3) {
        let v = r.i32()?;
        (v != 0).then_some(v)
    } else {
        None
    };
    Some(TeleportEntity {
        entity,
        x,
        y,
        style,
        kind,
        get_pos_from_player: flags.get(2),
        extra_info,
    })
}

/// `47 OpenSignResponse` (`MessageBuffer.cs:2376-2383`): index, tile, text,
/// then the two flag bytes.
fn read_sign_data(r: &mut NetReader) -> Option<SignData> {
    Some(SignData {
        sign: r.i16()?,
        x: r.i16()?,
        y: r.i16()?,
        text: r.str()?,
        sender: r.u8()?,
        flags: r.u8()?,
    })
}




impl S2c {
    #[deny(unreachable_patterns)]
    pub fn msg_id(&self) -> u8 {
        match self {
            Self::Disconnect(_) => id::DISCONNECT,
            Self::PasswordRequest => id::PASSWORD_REQUEST,
            Self::PlayerId { .. } => id::PLAYER_ID,
            Self::PlayerInfo(_) => id::PLAYER_INFO,
            Self::Inventory { .. } => id::PLAYER_INVENTORY,
            Self::WorldInfo(_) => id::WORLD_INFO,
            Self::Status { .. } => id::STATUS,
            Self::TileBlock(_) => id::TILE_BLOCK,
            Self::TileFrameSection(_) => id::TILE_FRAME_SECTION,
            Self::ServerInfo(_) => id::SERVER_INFO,
            Self::PlayerPlatformInfo(_) => id::PLAYER_PLATFORM_INFO,
            Self::CustomServerAck { .. } => id::CUSTOM_SERVER_ACK,
            Self::Unknown15 => id::UNKNOWN_15,
            Self::SectionRange(_) => id::SECTION_RANGE,
            Self::NetModule { .. } => id::NET_MODULE,
            Self::Projectile(_) => id::PROJECTILE,
            Self::ProjectileDead { .. } => id::PROJECTILE_DEAD,
            Self::NpcStrike(_) => id::NPC_STRIKE,
            Self::NpcStrikeAck => id::NPC_STRIKE_ACK,
            Self::InitialSpawn => id::INITIAL_SPAWN,
            Self::Ping => id::PING,
            Self::PlayLegacySound(_) => id::PLAY_LEGACY_SOUND,
            Self::NpcKilled { .. } => id::NPC_KILLED,
            Self::ProgressionEvent { .. } => id::PROGRESSION_EVENT,
            Self::PlayerActive { .. } => id::PLAYER_ACTIVE,
            Self::PlayerSpawn(_) => id::PLAYER_SPAWN,
            Self::PlayerHp { .. } => id::PLAYER_HP,
            Self::NpcInfo(_) => id::NPC_INFO,
            Self::ItemState(_) => id::ITEM_DROP,
            Self::ItemDead { .. } => id::ITEM_DEAD,
            Self::ItemOwner(_) => id::ITEM_OWNER,
            // AUDIT a14-n01-3 — a join/leave is the reference `14 PlayerActive`
            // (`active` 1/0; `MessageBuffer.cs:1114-1150`), and a clock push
            // is `18 SetTime` (`MessageBuffer.cs:1342-1350`).
            Self::Joined { .. } => id::PLAYER_ACTIVE,
            Self::Left { .. } => id::PLAYER_ACTIVE,
            Self::PlayerState(_) => id::PLAYER_STATE,
            Self::Time { .. } => id::SET_TIME,
            Self::CombatTextString(_) => id::COMBAT_TEXT_STRING,
            Self::PlayerStealth(_) => id::PLAYER_STEALTH,
            Self::NpcExtraValue(_) => id::NPC_EXTRA_VALUE,
            Self::TileEntitySharing(_) => id::TILE_ENTITY_SHARING,
            Self::ItemTweaker(_) => id::ITEM_TWEAKER,
            Self::SpawnInstancedItem(_) => id::SPAWN_INSTANCED_ITEM,
            Self::EmoteBubble(_) => id::EMOTE_BUBBLE,
            Self::Emoji(_) => id::EMOJI,
            Self::PlayerPortalTeleport(_) => id::TELEPORT_PLAYER_PORTAL,
            Self::MinionRestTarget(_) => id::MINION_REST_TARGET,
            Self::MinionAttackTarget(_) => id::MINION_ATTACK_TARGET,
            Self::NpcPortalTeleport(_) => id::NPC_PORTAL_TELEPORT,
            Self::TowerShields(_) => id::TOWER_SHIELDS,
            Self::NebulaLevelupRequest(_) => id::NEBULA_LEVELUP_REQUEST,
            Self::MoonlordCountdown(_) => id::MOONLORD_COUNTDOWN,
            Self::ShopOverride(_) => id::SHOP_OVERRIDE,
            Self::PoofOfSmoke(_) => id::POOF_OF_SMOKE,
            Self::SmartText(_) => id::SMART_TEXT,
            Self::WiredCannonShot(_) => id::WIRED_CANNON_SHOT,
            Self::SpecialFx(_) => id::SPECIAL_FX,
            Self::CrystalInvasionWipe => id::CRYSTAL_INVASION_WIPE,
            Self::CrystalInvasionWait(_) => id::CRYSTAL_INVASION_WAIT,
            Self::PlayerHurtV2(_) => id::PLAYER_HURT_V2,
            Self::PlayerDeathV2(_) => id::PLAYER_DEATH_V2,
            Self::Unused83 => id::UNUSED_83,
            Self::QuickStackBlocked(_) => id::QUICK_STACK_CHESTS,
            Self::DevCommands(_) => id::DEV_COMMANDS,
            Self::Unused25 => id::UNUSED_25,
            Self::Unused26 => id::UNUSED_26,
            Self::ReleaseItemOwnership(_) => id::RELEASE_ITEM_OWNERSHIP,
            Self::SocialHandshake => id::SOCIAL_HANDSHAKE,
            // AUDIT a14-n01-3 — the same kind split as `C2s::Edit` (`17`,
            // plus the `63/64` paint pair for kinds 4-7).
            Self::Edit { kind, .. } => match *kind {
                4 | 6 => id::TILE_PAINT,
                5 | 7 => id::WALL_PAINT,
                _ => id::TILE_EDIT,
            },
            Self::ChestItem(_) => id::CHEST_ITEM,
            Self::ChestUpdates(_) => id::CHEST_UPDATES,
            Self::CombatTextInt(_) => id::COMBAT_TEXT_INT,
            Self::PlayerChest(_) => id::PLAYER_CHEST,
            Self::SignData(_) => id::SIGN_DATA,
            Self::PlayerBuffs(_) => id::PLAYER_BUFFS,
            Self::NpcBuffs(_) => id::NPC_BUFFS,
            Self::UniqueTownNpcInfo(_) => id::UNIQUE_TOWN_NPC_INFO,
            Self::TilePaint(_) => id::TILE_PAINT,
            Self::WallPaint(_) => id::WALL_PAINT,
            Self::HitSwitch(_) => id::HIT_SWITCH,
            Self::PlayerChestIndex(_) => id::PLAYER_CHEST_INDEX,
            Self::ChestSize(_) => id::CHEST_SIZE,
            Self::ChestName(_) => id::CHEST_NAME,
            Self::TogglePvp(_) => id::TOGGLE_PVP,
            Self::PlayerMana(_) => id::PLAYER_MANA,
            Self::TeamChange(_) => id::TEAM_CHANGE,
            Self::NpcHouse(_) => id::NPC_HOUSE,
            Self::TravelShop(_) => id::TRAVEL_SHOP,
            Self::AnglerQuest(_) => id::ANGLER_QUEST,
            Self::RevengeMarker(_) => id::REVENGE_MARKER,
            Self::DeadPlayer { .. } => id::DEAD_PLAYER,
            Self::MiscEventValue(_) => id::MISC_EVENT_VALUES,
            Self::ProjectileTrackers(_) => id::PROJECTILE_TRACKERS,
            Self::GolfBallInCup(_) => id::GOLF_BALL_IN_CUP,
            Self::MassWireOperationPay(_) => id::MASS_WIRE_OPERATION_PAY,
            Self::SyncLoadout(_) => id::SYNC_LOADOUT,
            Self::TamperWithNpc(_) => id::TAMPER_WITH_NPC,
            Self::CavernMonsterTypes(_) => id::CAVERN_MONSTER_TYPES,
            Self::NpcDebuffDamage(_) => id::NPC_DEBUFF_DAMAGE,
            Self::TileEdit(_) => id::TILE_EDIT,
            Self::DoorToggle(_) => id::DOOR_TOGGLE,
            Self::TilePicking(_) => id::TILE_PICKING,
            Self::ExtraSpawnLoaded { .. } => id::EXTRA_SPAWN_LOADED,
            Self::HealPlayer(_) => id::HEAL_PLAYER,
            Self::PlayerHeal(_) => id::PLAYER_HEAL,
            Self::TalkNpc(_) => id::TALK_NPC,
            Self::PlayerZone(_) => id::PLAYER_ZONE,
            Self::ItemAnim(_) => id::ITEM_ANIM,
            Self::ManaEffect(_) => id::MANA_EFFECT,
            Self::MiscDataSync(_) => id::MISC_DATA_SYNC,
            Self::TeleportEntity(_) => id::TELEPORT_ENTITY,
            Self::TemporaryAnimation(_) => id::TEMPORARY_ANIMATION,
            Self::InvasionProgress(_) => id::INVASION_PROGRESS,

            Self::WorldEvilBytes(_) => id::WORLD_EVIL_BYTES,
            Self::InstrumentSound(_) => id::INSTRUMENT_SOUND,
            Self::QuestsCountSync(_) => id::QUESTS_COUNT_SYNC,
            Self::PlaceObject(_) => id::PLACE_OBJECT,
            Self::Unknown44 => id::UNKNOWN_44,
            Self::Unknown67 => id::UNKNOWN_67,
            Self::LiquidUpdate(_) => id::LIQUID_UPDATE,
            Self::LockAndUnlock(_) => id::LOCK_AND_UNLOCK,
            Self::RemoveRevengeMarker(_) => id::REMOVE_REVENGE_MARKER,
            Self::UpdatePlayerLuckFactors(_) => id::UPDATE_PLAYER_LUCK_FACTORS,
            Self::LucyPopup(_) => id::LUCY_POPUP,
            Self::SpectatePlayer(_) => id::SPECTATE_PLAYER,
            Self::FinishedConnecting => id::FINISHED_CONNECTING,
            Self::CountsAsHost(_) => id::COUNTS_AS_HOST,
            Self::ShimmerAction(_) => id::SHIMMER_ACTIONS,
            Self::ItemUseSound { .. } => id::ITEM_USE_SOUND,
            Self::ItemPosition(_) => id::ITEM_POSITION,
            Self::DisplayDollSync(_) => id::TE_DISPLAY_DOLL_SYNC,
            Self::TileEntityInteraction(_) => id::TE_INTERACTION_REQUEST,
            Self::HatRackItemSync(_) => id::TE_HAT_RACK_ITEM_SYNC,
            Self::SetTime(_) => id::SET_TIME,
            Self::PlayerBuffPvp(_) => id::ADD_PLAYER_BUFF_PVP,
            Self::SyncDodge(_) => id::SYNC_DODGE,
        }
    }
}




/// `msg 18 SetTime`'s body (`NetMessage.cs:537-542`): the day flag as one
/// byte, `(int)Main.time`, then the `Main.sunModY`/`moonModY` offsets — both
/// `short` (`Main.cs:1185`/`:1187`). The reader is client-only
/// (`MessageBuffer.cs:1342-1350`, `netMode == 1`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SetTime {
    pub day_time: bool,
    /// `Main.time` — the wire is an `int`; the port's clock is the f64 ticks.
    pub time: i32,
    pub sun_mod_y: i16,
    pub moon_mod_y: i16,
}




/// `msg 51 MiscDataSync`'s body (`NetMessage.cs:1010-1013`): two bytes —
/// `number` (the subject: a player slot for kinds 1/2, an NPC slot for kind
/// 4) and `number2`, the kind switch (`MessageBuffer.cs:2557-2612`):
/// 1 SpawnSkeletron, 2 the Item1 use sound at the player, 3 Sundialing
/// (host-only), 4 BigMimicSpawnSmoke, 5 the TorchGod bestiary kill
/// (host-only), 6 Moondialing (host-only). The host forces the subject to
/// the sender (`:2485-2488`). W4-c27.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MiscDataSync {
    pub player_id: u8,
    pub kind: u8,
}

/// `msg 55 AddPlayerBuffPvP`'s body (`NetMessage.cs:1041-1045`): the player
/// id, `(ushort)number2` the buff type and `(int)number3` the time
/// (`MessageBuffer.cs:2596-2598`). The host applies only when BOTH players
/// are hostile and `Main.pvpBuff[type]` (`:2599`) and sends it to the TARGET
/// alone (`:2603`); the client applies only to itself (`:2599`'s second
/// clause) via `AddBuff(fromNetPvP: true)` (`:2607`, `Player.cs:5287-5290`
/// skips the time extension). W4-c27.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerBuffPvp {
    pub player_id: u8,
    pub buff_type: u16,
    pub time: i32,
}

/// `msg 62 SyncDodge`'s body (`NetMessage.cs:1077-1080`): the player id and
/// `(byte)number2`, the dodge kind — 1 Ninja, 2 Shadow, 4 BrainOfConfusion,
/// 5 MysticSash (`MessageBuffer.cs:2887-2902`; 3 is the retired Holy dodge,
/// no arm). The host forces the id to the sender (`:2883-2886`), runs the
/// dodge on the subject and relays to the others (`:2903-2906`). Send sites:
/// `Player.NinjaDodge` (`Player.cs:38163`), `ShadowDodge` (`:38038`),
/// `BrainOfConfusionDodge` (`:38053`), `DoMysticSashDodge` (`:38115`).
/// W4-c27.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SyncDodge {
    pub player_id: u8,
    pub kind: u8,
}


// ===========================================================================
// Messages
// ===========================================================================






/// `33 SyncPlayerChest` (`MessageBuffer.cs:1995-2012`, case 33): the length byte gates
/// the name - `1..=20` reads it, `255` is a refused name and anything else is
/// treated as "no name" (`num24 = 0`).
fn read_player_chest(r: &mut NetReader) -> Option<PlayerChest> {
    let chest = r.i16()?;
    let x = r.i16()?;
    let y = r.i16()?;
    let mut name_len = r.u8()?;
    let name = if name_len != 0 {
        if name_len <= 20 {
            // `MessageBuffer.cs:2004-2007`: the outer length byte is kept
            // unchanged; the text's own 7-bit length follows it.
            r.str()?
        } else {
            if name_len != 255 {
                name_len = 0;
            }
            String::new()
        }
    } else {
        String::new()
    };
    Some(PlayerChest {
        chest,
        x,
        y,
        name_len,
        name,
    })
}


/// `163 ServerInfo` (`NetMessage.cs:1715-1757`, reader
/// `MessageBuffer.cs:4594-4618`): the host header a freshly accepted slot
/// receives right after `Activate` (`Netplay.cs:255-256`). The C# client
/// stores `maxNetPlayers` and the remote-IP trio; the rest feeds the join
/// UI (`Main.worldName`/`HasCrimson`/`GameMode`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServerInfo {
    /// `Netplay.ListenPort` (int).
    pub port: i32,
    /// `Main.worldName`.
    pub world_name: String,
    /// `Dns.GetHostName()` (the C# falls back to `Environment.MachineName`).
    pub host_name: String,
    /// `(ushort)Main.maxTilesX`.
    pub max_tiles_x: u16,
    /// `Main.ActiveWorldFileData.HasCrimson`.
    pub has_crimson: bool,
    /// `Main.ActiveWorldFileData.GameMode` (int).
    pub game_mode: i32,
    /// `(byte)Main.maxNetPlayers`.
    pub max_net_players: u8,
    /// `(byte)` active player count.
    pub players: u8,
    /// The unconditional empty placeholder string (`writer.Write(string.Empty)`).
    pub placeholder: String,
    /// `UPNPUtility.PortMapped`; when true the external address + port follow.
    pub port_mapped: bool,
    pub external_address: String,
    pub external_port: i32,
}

impl ServerInfo {
    fn write_to(&self, w: NetWriter) -> NetWriter {
        // `NetMessage.cs:1729-1751` — the nine unconditional fields.
        let w = w
            .i32(self.port)
            .str(&self.world_name)
            .str(&self.host_name)
            .u16(self.max_tiles_x)
            .bool(self.has_crimson)
            .i32(self.game_mode)
            .u8(self.max_net_players)
            .u8(self.players)
            .str(&self.placeholder)
            .bool(self.port_mapped);
        // `:1752-1756` — the UPNP-mapped tail.
        if self.port_mapped {
            w.str(&self.external_address).i32(self.external_port)
        } else {
            w
        }
    }

    fn read_from(r: &mut NetReader) -> Option<Self> {
        let port = r.i32()?;
        let world_name = r.str()?;
        let host_name = r.str()?;
        let max_tiles_x = r.u16()?;
        let has_crimson = r.bool()?;
        let game_mode = r.i32()?;
        let max_net_players = r.u8()?;
        let players = r.u8()?;
        let placeholder = r.str()?;
        let port_mapped = r.bool()?;
        let (external_address, external_port) = if port_mapped {
            (r.str()?, r.i32()?)
        } else {
            (String::new(), 0)
        };
        Some(Self {
            port,
            world_name,
            host_name,
            max_tiles_x,
            has_crimson,
            game_mode,
            max_net_players,
            players,
            placeholder,
            port_mapped,
            external_address,
            external_port,
        })
    }
}

/// `164 PlayerPlatformInfo` (`NetMessage.cs:1759-1779`, reader
/// `MessageBuffer.cs:4620-4635`): the peer's platform account id. The host
/// re-reads only its own slot (`num6 == whoAmI`); a client stores the
/// `PlatformUser` on the peer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerPlatformInfo {
    /// `(byte)player` — the slot.
    pub slot: u8,
    /// `(byte)UserData.PlatformId` (`PlatformUser.Platform`: Nintendo = 5,
    /// `Unknown_PC` = 9).
    pub platform: u8,
    /// `UserData.PlayerId` ("" when the C# field is null).
    pub player_id: String,
    /// `UserData.PlatformName` — written only on Nintendo.
    pub platform_name: Option<String>,
    /// `Netplay.DoesPlayerSlotCountAsAHost(slot)`.
    pub host: bool,
}

impl PlayerPlatformInfo {
    /// `PlatformUser.Platform.Nintendo` (`PlatformUser.cs`).
    pub const NINTENDO: u8 = 5;

    fn write_to(&self, w: NetWriter) -> NetWriter {
        let w = w
            .u8(self.slot)
            .u8(self.platform)
            .str(&self.player_id);
        let w = if self.platform == Self::NINTENDO {
            w.str(self.platform_name.as_deref().unwrap_or(""))
        } else {
            w
        };
        w.bool(self.host)
    }

    fn read_from(r: &mut NetReader) -> Option<Self> {
        let slot = r.u8()?;
        let platform = r.u8()?;
        let player_id = r.str()?;
        let platform_name = if platform == Self::NINTENDO {
            Some(r.str()?)
        } else {
            None
        };
        let host = r.bool()?;
        Some(Self {
            slot,
            platform,
            player_id,
            platform_name,
            host,
        })
    }
}

impl S2c {

    #[deny(unreachable_patterns)]
    pub fn encode(&self) -> Vec<u8> {
        // The tile messages build their frame directly: the deflate blob and
        // the uncompressed per-tile bodies bypass the builder chain.
        match self {
            Self::TileBlock(b) => return b.frame(),
            Self::SectionRange(r) => return r.frame(),
            Self::NetModule { module, body } => {
                // An empty body is a dropped module frame (`module_body`'s
                // oversize drop, `netmodules.rs`): emit no frame at all.
                if body.is_empty() {
                    return Vec::new();
                }
                return NetWriter::open(id::NET_MODULE)
                    .u16(*module)
                    .raw(body)
                    .finish();
            }
            Self::Projectile(p) => return p.frame(),
            Self::ProjectileDead { key, x, y } => {
                return NetWriter::open(id::PROJECTILE_DEAD)
                    .i32(*key)
                    .f32(*x)
                    .f32(*y)
                    .finish();
            }
            _ => {}
        }
        let w = NetWriter::open(self.msg_id());
        let w = match self {
            Self::Disconnect(reason) => match reason {
                DisconnectReason::Literal(s) => w.u8(0).str(s),
                DisconnectReason::Key { key, subs } => write_keyed_text(w, key, subs),
            },
            Self::PasswordRequest => w,
            Self::PlayerId { player_id } => w.u8(*player_id).bool(false),
            Self::PlayerInfo(pi) => pi.write_to(w),
            // `NetMessage.cs:205-223`: the S2c relay reuses the same writer
            // arm as the client sync (empty-item canonicalisation included).
            Self::Inventory {
                player_id,
                slot,
                item,
            } => write_synced_inventory(w, *player_id, *slot, item),
            Self::WorldInfo(wi) => wi.write_to(w),
            // `MessageBuffer.cs:858`: the server sends `Lang.inter[44]`
            // (`LegacyInterface.44`) as a `NetworkText` LocalizationKey (mode
            // 2), not a literal; other Status texts stay mode 0 (c6949).
            Self::Status { text, max, flags } => {
                let w = if *text == crate::lang::inter(44) {
                    write_keyed_text(w, "LegacyInterface.44", &[])
                } else {
                    w.u8(0).str(text)
                };
                w.i32(*max).u8(*flags)
            }
            // `NetMessage.cs:427-432` — four (short)s, verbatim order.
            Self::TileFrameSection(t) => w.i16(t.start_x).i16(t.start_y).i16(t.end_x).i16(t.end_y),
            Self::ServerInfo(s) => s.write_to(w),
            Self::PlayerPlatformInfo(p) => p.write_to(w),
            Self::CustomServerAck { ack } => w.u7(*ack),
            Self::Unknown15 => w,
            Self::InitialSpawn => w,
            Self::Ping => w,
            Self::PlayLegacySound(s) => s.write_to(w),
            Self::NpcKilled { npc } => w.i16(*npc),
            Self::ProgressionEvent { event_id } => w.i16(*event_id),
            Self::PlayerActive { player_id, active } => w.u8(*player_id).u8(u8::from(*active)),
            // `NetMessage.cs:433-445`: (byte)number leads the spawn body.
            Self::PlayerSpawn(s) => w
                .u8(s.player_id)
                .i16(s.x)
                .i16(s.y)
                .i32(s.respawn_timer)
                .i16(s.deaths_pve)
                .i16(s.deaths_pvp)
                .u8(s.team)
                .u8(s.spawn_context),
            Self::PlayerHp {
                player_id,
                hp,
                max_hp,
            } => w.u8(*player_id).i16(*hp).i16(*max_hp),
            Self::NpcInfo(n) => n.write_to(w),
            Self::ItemState(d) => d.write_to(w),
            Self::ItemDead { slot } => w.i16(*slot),
            Self::ItemOwner(o) => o.write_to(w),
            // AUDIT a14-n01-3 — reference bodies. `14` is
            // (byte player, byte active) (`NetMessage.cs:521-524`); the name
            // is not part of `14` and already rides `4 PlayerInfo` on join
            // (`netglue`'s `host_slot_join_complete`).
            Self::Joined { id, .. } => w.u8(*id as u8).u8(1),
            Self::Left { id } => w.u8(*id as u8).u8(0),
            Self::PlayerState(ps) => ps.write_to(w),
            // `18`: (byte day, int time, short sunModY, short moonModY)
            // (`NetMessage.cs:537-542`); the reader is `MessageBuffer.cs:1342-1350`.
            Self::Time {
                time,
                day,
                sun_mod_y,
                moon_mod_y,
            } => w
                .u8(u8::from(*day))
                .i32(*time as i32)
                .i16(*sun_mod_y)
                .i16(*moon_mod_y),
            Self::NpcStrike(st) => st.write_to(w),
            // `SendData` has no case 162 — the bare id is the whole frame.
            Self::NpcStrikeAck => w,
            // `25/26/44/67/83` have no writer arm; bare frames mirror the
            // reader's ignore group (`MessageBuffer.cs:4483-4490`).
            Self::Unused25
            | Self::Unused26
            | Self::Unknown44
            | Self::Unknown67
            | Self::Unused83
            | Self::SocialHandshake => w,
            // `NetMessage.cs:948-951` / `:987-995` — the same bodies as C2s.
            Self::ReleaseItemOwnership(r) => w.i16(r.slot).bool(r.force_assign_to_server),
            // AUDIT a14-n01-3 — the reference bodies (`17` for the edit
            // kinds 0-3, `63/64` for the paint kinds 4-7), same shape as
            // `C2s::Edit`.
            Self::Edit { x, y, kind, tile, style } => match *kind {
                4 => w.i16(*x as i16).i16(*y as i16).u8(*tile as u8).u8(0),
                5 => w.i16(*x as i16).i16(*y as i16).u8(*tile as u8).u8(0),
                6 => w.i16(*x as i16).i16(*y as i16).u8(*tile as u8).u8(1),
                7 => w.i16(*x as i16).i16(*y as i16).u8(*tile as u8).u8(1),
                // Kinds 0/2 write `num191` (`tile`: the fail flag, 1 => fail),
                // kinds 1/3 the tile/wall type — the `17` body's `num191`
                // (`MessageBuffer.cs:1178`); the trailing byte is `num192`
                // (`:1177`), the placement style.
                0 | 2 => w
                    .u8(*kind)
                    .i16(*x as i16)
                    .i16(*y as i16)
                    .i16(*tile as i16)
                    .u8(*style),
                _ => w
                    .u8(*kind)
                    .i16(*x as i16)
                    .i16(*y as i16)
                    .i16(*tile as i16)
                    .u8(*style),
            },
            Self::ChestItem(c) => w
                .i16(c.chest)
                .u8(c.slot)
                .i16(c.stack)
                .u8(c.prefix)
                .i16(c.kind),
            // `NetMessage.cs:921-936` — the server branch writes `number5`.
            Self::ChestUpdates(c) => w
                .u8(c.action)
                .i16(c.x)
                .i16(c.y)
                .i16(c.style)
                .i16(c.chest),
            // `NetMessage.cs:1192-1200` — two floats, RGB, (int)amount.
            Self::CombatTextInt(t) => w.f32(t.x).f32(t.y).rgb(t.color).i32(t.amount),
            Self::PlayerChest(c) => {
                // `NetMessage.cs:887-920`: the length byte is normalised —
                // a `>20` (non-255) name is refused as `255`; only `1..=20`
                // writes the text after the byte (`:903-910`).
                let name_len = if c.name_len > 20 { 255 } else { c.name_len };
                let w = w.i16(c.chest).i16(c.x).i16(c.y).u8(name_len);
                if (1..=20).contains(&name_len) {
                    w.str(&c.name)
                } else {
                    w
                }
            }
            Self::SignData(s) => w
                .i16(s.sign)
                .i16(s.x)
                .i16(s.y)
                .str(&s.text)
                .u8(s.sender)
                .u8(s.flags),
            Self::PlayerBuffs(b) => {
                let mut w = w.u8(b.player_id);
                // `NetMessage.cs:1005-1018`: only `buffType[l] > 0` entries
                // ride the wire; the `(ushort)0` terminator follows. A zero
                // in `buffs` must not be written (it would terminate early).
                for id in b.buffs.iter().filter(|id| **id > 0) {
                    w = w.u16(*id);
                }
                w.u16(0)
            }
            Self::NpcBuffs(nb) => {
                let mut w = w.i16(nb.npc);
                // `NetMessage.cs:1033-1049`: only pairs with `num2 > 0 &&
                // num3 > 0` are written; the `(ushort)0` terminator follows.
                for (id, time) in nb.buffs.iter().filter(|p| p.0 > 0 && p.1 > 0) {
                    w = w.u16(*id).u16(*time);
                }
                w.u16(0)
            }
            // `NetMessage.cs:1055-1063`: (short)npc, then the
            // `Main.netMode == 2` answer's string + (int) variation.
            Self::UniqueTownNpcInfo(t) => {
                let w = w.i16(t.npc);
                match &t.info {
                    Some((name, variation)) => w.str(name).i32(*variation),
                    None => w,
                }
            }
            // `NetMessage.cs:1091-1097`: short x + short y + byte paint +
            // byte coat.
            Self::TilePaint(p) | Self::WallPaint(p) => {
                w.i16(p.x).i16(p.y).u8(p.paint).u8(p.coat)
            }
            // `NetMessage.cs:1098-1118`: BitsByte + (short)entity + the
            // destination floats + (byte)style + the gated (int)extraInfo.
            Self::TeleportEntity(t) => {
                let w = w
                    .bitsbyte(t.flags())
                    .i16(t.entity)
                    .f32(t.x)
                    .f32(t.y)
                    .u8(t.style);
                match t.extra_info {
                    Some(v) if v != 0 => w.i32(v),
                    _ => w,
                }
            }
            // `NetMessage.cs:1120-1123`: (byte)player + (short)heal.
            Self::HealPlayer(h) => w.u8(h.player_id).i16(h.heal),
            // `NetMessage.cs:1167-1172`: (short)animationType +
            // (ushort)tileType + (short)x + (short)y.
            Self::TemporaryAnimation(a) => w
                .i16(a.animation_type)
                .u16(a.tile_type)
                .i16(a.x)
                .i16(a.y),
            // `NetMessage.cs:1173-1178`: (int)progress + (int)max +
            // (sbyte)icon + (sbyte)wave.
            Self::InvasionProgress(p) => w
                .i32(p.progress)
                .i32(p.progress_max)
                .i8(p.icon)
                .i8(p.wave),
            Self::HitSwitch(h) => w.i16(h.x).i16(h.y),
            // `NetMessage.cs:543-548`: action byte, two shorts, then the
            // direction byte written as `(number4 == 1f) ? 1 : 0` (`:547`).
            Self::DoorToggle(d) => w
                .u8(d.action)
                .i16(d.x)
                .i16(d.y)
                // `NetMessage.cs:547`: `number4 == 1f ? 1 : 0`.
                .u8(u8::from(d.direction == 1)),
            Self::PlayerChestIndex(c) => w.u8(c.player_id).i16(c.chest),
            Self::ChestSize(c) => w.i16(c.chest).i16(c.size),
            Self::ChestName(c) => w.i16(c.chest).i16(c.x).i16(c.y).str(&c.name),
            Self::TogglePvp(t) => w.u8(t.player_id).bool(t.hostile),
            // (35/36 encode at the d96 arms below — keep-one at the g48 merge.)
            Self::PlayerMana(m) => w.u8(m.player_id).i16(m.mana).i16(m.max_mana),
            Self::TeamChange(t) => w.u8(t.player_id).u8(t.team),
            Self::NpcHouse(h) => w.i16(h.npc).i16(h.home_x).i16(h.home_y).u8(h.status),
            Self::TravelShop(s) => {
                let mut w = w;
                // `NetMessage.cs:1144-1151`: always `Main.TravelShopMaxSlots`
                // (40) shorts, independent of `items.len()`; a short vector
                // pads with 0 (AUDIT 18/a18-215).
                for i in 0..TRAVEL_SHOP_MAX_SLOTS {
                    w = w.i16(s.items.get(i).copied().unwrap_or(0));
                }
                w
            }
            Self::AnglerQuest(q) => w.u8(q.quest).bool(q.finished),
            Self::RevengeMarker(m) => w
                .i32(m.unique_id)
                .f32(m.x)
                .f32(m.y)
                .i32(m.npc_net_id)
                .f32(m.npc_hp_percent)
                .i32(m.npc_type)
                .i32(m.npc_ai_style)
                .i32(m.coins_value)
                .f32(m.base_value)
                .bool(m.spawned_from_statue),
            Self::DeadPlayer { player_id } => w.u8(*player_id),
            Self::MiscEventValue(v) => w.u8(v.kind).i32(v.value),
            Self::ProjectileTrackers(t) => w
                .u8(t.player_id)
                .i32(t.piggy_bank.key)
                .i16(t.piggy_bank.kind)
                .i32(t.void_lens.key)
                .i16(t.void_lens.kind),
            // `NetMessage.cs:1551-1557` — the relay writes the same case-128
            // arm (`MessageBuffer.cs:4067` re-sends with number5/6 = x/y).
            Self::GolfBallInCup(g) => w.u8(g.owner).u16(g.x).u16(g.y).u16(g.hits).u16(g.ball_type),
            // `NetMessage.cs:1449-1453` — (short)type, (short)count, (byte)plr.
            Self::MassWireOperationPay(p) => w.i16(p.item_type).i16(p.count).u8(p.player),
            Self::SyncLoadout(l) => w.u8(l.player_id).u8(l.loadout).u16(l.hide_accessory),
            // `NetMessage.cs:1019-1022`: (byte)subject + (byte)kind — the
            // host's kind-2 echo (`MessageBuffer.cs:2498`).
            Self::MiscDataSync(m) => w.u8(m.player_id).u8(m.kind),
            // `NetMessage.cs:1098-1118`: BitsByte + (short)entity + the
            // destination floats + (byte)style + the gated (int)extraInfo.
            // ---- S1-I-1 wave B ----
            // (`11 TileFrameSection` encodes at the d89 arm above — keep-one.)
            // `NetMessage.cs:1563-1574`: (ushort)npc, (byte)kind; kind 1
            // appends (int)time + (short)fromWho.
            Self::TamperWithNpc(t) => {
                let w = w.u16(t.npc).u8(t.kind);
                // `NetMessage.cs:1567-1571`: the tail is gated on
                // `(byte)number2 == 1`, not on the presence of stored values.
                // A `kind == 1, immune == None` record still writes the tail
                // (zeros) so the decoder's shared gate parses it.
                if t.kind == 1 {
                    let (time, from_who) = t.immune.unwrap_or((0, 0));
                    w.i32(time).i16(from_who)
                } else {
                    w
                }
            }
            // `NetMessage.cs:1605-1615`: the 2×3 grid, row-major (ushort)s.
            Self::CavernMonsterTypes(c) => {
                let mut w = w;
                for row in &c.types {
                    for ty in row {
                        w = w.u16(*ty);
                    }
                }
                w
            }
            // `NetMessage.cs:1682-1685`: (byte)npc, (short)damage.
            Self::NpcDebuffDamage(d) => w.u8(d.npc).i16(d.damage),
            // `NetMessage.cs:1484-1487`: (byte)number, (byte)number2.
            Self::Emoji(e) => w.u8(e.player_id).u8(e.emote_id),
            // `SendData` has no case 162 — the bare id is the whole frame.
            // `NetMessage.cs:1055-1063`: (short)npc, then the netMode == 2
            // answer's string + (int) variation.
            // `NetMessage.cs:1351-1356`: (short)npc, (int)value, float x, y
            // — the host relay carries the accumulated extraValue.
            Self::NpcExtraValue(e) => w.i16(e.npc).i32(e.value).f32(e.x).f32(e.y),
            // ---- S1-I-1 wave B ----
            // `NetMessage.cs:530-536`.
            Self::TileEdit(t) => w.u8(t.kind).i16(t.x).i16(t.y).i16(t.value).u8(t.style),
            // `NetMessage.cs:537-542`.
            // `NetMessage.cs:1539-1544`.
            Self::TilePicking(p) => w.u8(p.player_id).i16(p.x).i16(p.y).u8(p.damage),
            // `NetMessage.cs:1695-1697`: one byte.
            Self::ExtraSpawnLoaded { player_id } => w.u8(*player_id),

            // `NetMessage.cs:937-940`: (byte)number + (short)number2.
            Self::PlayerHeal(h) => w.u8(h.player_id).i16(h.amount),
            // `NetMessage.cs:960-963`: (byte)number + (short)talkNPC.
            Self::TalkNpc(t) => w.u8(t.player_id).i16(t.npc),
            // `NetMessage.cs:941-952`: (byte)number + zone1..5 + (byte)townNPCs.
            Self::PlayerZone(z) => w
                .u8(z.player_id)
                .bitsbyte(z.zone1)
                .bitsbyte(z.zone2)
                .bitsbyte(z.zone3)
                .bitsbyte(z.zone4)
                .bitsbyte(z.zone5)
                .u8(z.town_npcs),
            // `NetMessage.cs:964-969` (case 41): (byte)number + itemRotation + (short)itemAnimation.
            Self::ItemAnim(a) => w
                .u8(a.player_id)
                .f32(a.rotation)
                .i16(a.animation)
                .i16(a.animation_max),
            // `NetMessage.cs:975-978` (case 43): (byte)number + (short)number2.
            Self::ManaEffect(m) => w.u8(m.player_id).i16(m.amount),
            // `NetMessage.cs:1064-1068`: tGood, tEvil, tBlood — three bytes.
            Self::WorldEvilBytes(e) => w.u8(e.good).u8(e.evil).u8(e.blood),
            // `NetMessage.cs:1069-1072` — the shared body.
            Self::InstrumentSound(s) => w.u8(s.player_id).f32(s.pitch),
            // `NetMessage.cs:1162-1166` — the shared quest/golf body.
            Self::QuestsCountSync(q) => w
                .u8(q.player_id)
                .i32(q.angler_quests_finished)
                .i32(q.golfer_score),
            // `NetMessage.cs:1179-1187` — the shared placement body.
            Self::PlaceObject(p) => w
                .i16(p.x)
                .i16(p.y)
                .i16(p.kind)
                .i16(p.style)
                .u8(p.alternative)
                .i8(p.random)
                .bool(p.direction),
            // `NetMessage.cs:996-1004` — the same liquid body as C2s.
            Self::LiquidUpdate(l) => w.i16(l.x).i16(l.y).u8(l.liquid).u8(l.liquid_type),
            // `NetMessage.cs:1023-1027` — the same lock body as C2s (the
            // host relay re-sends `number = 0`, never on the wire).
            Self::LockAndUnlock(l) => w.u8(l.action).i16(l.x).i16(l.y),
            // `NetMessage.cs:1201-1209` — float pair, RGB, NetworkText.
            Self::CombatTextString(t) => {
                let w = w.f32(t.x).f32(t.y).rgb(t.color);
                t.text.clone().write_to(w)
            }
            // `NetMessage.cs:1210-1217` — byte id + float stealth.
            Self::PlayerStealth(s) => w.u8(s.player_id).f32(s.stealth),
            // `NetMessage.cs:1351-1356` — short npc, int value, two floats.
            // `NetMessage.cs:1229-1239` — int id, bool present, then the
            // networkSend record when present (the raw bytes carry it).
            Self::TileEntitySharing(t) => {
                let w = w.i32(t.id).bool(!t.record.is_empty());
                w.raw(&t.record)
            }
            // `NetMessage.cs:1245-1301` — the gated inner-stat writes.
            Self::ItemTweaker(t) => t.write_to(w),
            // `NetMessage.cs:646-669` — the shared 21/90 body.
            Self::SpawnInstancedItem(d) => d.write_to(w),
            // `NetMessage.cs:1312-1349`: int id + byte anchor kind; the tail
            // rides unless the kind is 255. The anchor payload is PER KIND
            // (kind 0 NPC `(ushort)`, 1 Player `(byte)`, 2 Projectile
            // `(int)key`, 3/none nothing), then `(ushort)lifeTime` and
            // `(byte)emote` — no metadata tail (AUDIT a14-g06-4 / a14-n08-2 /
            // a14-n08-3 / a14-n10-3).
            Self::EmoteBubble(b) => {
                let w = w.i32(b.id).u8(b.anchor_kind);
                if b.anchor_kind == 255 {
                    w
                } else {
                    let w = match b.anchor_kind {
                        0 => w.u16(b.anchor_index as u16),
                        1 => w.u8(b.anchor_index as u8),
                        2 => w.i32(b.anchor_index as i32),
                        _ => w,
                    };
                    w.u16(b.life_time).u8(b.emote as u8)
                }
            }
            // `NetMessage.cs:1367-1376` — byte player, short color, dest
            // floats, live-velocity floats.
            Self::PlayerPortalTeleport(p) => w
                .u8(p.player)
                .i16(p.color_index)
                .f32(p.x)
                .f32(p.y)
                .f32(p.velocity_x)
                .f32(p.velocity_y),
            // `NetMessage.cs:1120-1123`: (byte)number + (short)number2.
            // `NetMessage.cs:1383-1386`: (byte)number + WriteVector2.
            Self::MinionRestTarget(m) => w.u8(m.player_id).f32(m.x).f32(m.y),
            // `NetMessage.cs:1387-1390`: (byte)number + (short)target.
            Self::MinionAttackTarget(m) => w.u8(m.player_id).i16(m.npc),
            // `NetMessage.cs:1401-1406`: four ushorts, Solar/Vortex/Nebula/
            // Stardust order.
            Self::TowerShields(t) => w.u16(t.solar).u16(t.vortex).u16(t.nebula).u16(t.stardust),
            // `NetMessage.cs:1430-1432`: the HalfVector2's PackedValue.
            Self::PoofOfSmoke(p) => w.u32(p.packed),
            // `NetMessage.cs:1401-1406`: the four shields in written order.
            // `NetMessage.cs:1391-1400`: (ushort)npc + (short)color + the
            // destination floats + WriteVector2(the NPC's live velocity).
            Self::NpcPortalTeleport(p) => w
                .u16(p.npc)
                .i16(p.color_index)
                .f32(p.x)
                .f32(p.y)
                .f32(p.velocity_x)
                .f32(p.velocity_y),
            // `NetMessage.cs:1433-1441`: (short)damage + float knockback +
            // (short)x/y/angle/ammo + (byte)owner.
            Self::WiredCannonShot(c) => w
                .i16(c.damage)
                .f32(c.knockback)
                .i16(c.x)
                .i16(c.y)
                .i16(c.angle)
                .i16(c.ammo)
                .u8(c.owner),
            // `NetMessage.cs:1312-1350`: int id + byte anchor kind; the tail
            // rides unless the kind is 255, and the metadata short only when
            // the signed emote is negative.
            // `NetMessage.cs:937-940`: (byte)number + (short)number2.
            // `NetMessage.cs:960-963`: (byte)number + (short)talkNPC.
            // `NetMessage.cs:941-952`: (byte)number + zone1..5 + (byte)townNPCs.
            // `NetMessage.cs:964-969`: (byte)number + itemRotation + (short)itemAnimation.
            // `NetMessage.cs:975-978`: (byte)number + (short)number2.
            // `NetMessage.cs:1019-1022`: (byte)subject + (byte)kind — the
            // host's kind-2 echo (`MessageBuffer.cs:2498`).
            // `NetMessage.cs:1098-1118`: BitsByte + (short)entity + the
            // destination floats + (byte)style + the gated (int)extraInfo.
            // `NetMessage.cs:1167-1172`: (short)animationType +
            // (ushort)tileType + (short)x + (short)y.
            // `NetMessage.cs:1173-1178`: (int)progress + (int)max +
            // (sbyte)icon + (sbyte)wave.
            // `NetMessage.cs:1367-1376`: (byte)player + (short)color + the
            // destination floats + WriteVector2(the player's live velocity).
            // `NetMessage.cs:1407-1412`: byte picker + ushort buffType + the
            // picker-centre floats.
            Self::NebulaLevelupRequest(n) => {
                w.u8(n.player_id).u16(n.buff_type).f32(n.x).f32(n.y)
            }
            // `NetMessage.cs:1413-1416`: the two NPC statics as raw ints,
            // MaxMoonLordCountdown first.
            Self::MoonlordCountdown(m) => w.i32(m.max).i32(m.countdown),
            // `104 ShopOverride` — the C# 1.4.6.2 **writer** shape
            // (`NetMessage.cs:1417-1424`): byte slot, short type, FLOAT stack
            // (`:1420`: `((short)number3 < 0) ? 0f : number3`, 4 bytes), byte
            // prefix, int value, byte buyOnce = 13 body bytes. The C# reader
            // (`MessageBuffer.cs:3811-3831`) reads the stack as a 2-byte short
            // (`:3817`, 11 body bytes); the decoder accepts BOTH shapes by
            // remaining length, so the writer-shape frame round-trips and a
            // vanilla reader-shape frame still parses.
            Self::ShopOverride(s) => w
                .u8(s.slot)
                .i16(s.kind)
                .f32(if s.stack < 0 { 0.0 } else { s.stack as f32 })
                .u8(s.prefix)
                .i32(s.value)
                .u8(u8::from(s.buy_once)),
            // `NetMessage.cs:1430-1432`: the HalfVector2's PackedValue.
            // `NetMessage.cs:775-781`: the three RGB bytes, the NetworkText,
            // the short width limit.
            Self::SmartText(t) => {
                let w = w.u8(t.color.0).u8(t.color.1).u8(t.color.2);
                let w = t.text.clone().write_to(w);
                w.i16(t.width_limit)
            }
            // `NetMessage.cs:1433-1441`: (short)damage + float knockback +
            // (short)x/y/angle/ammo + (byte)owner.
            // `NetMessage.cs:1413-1416`: the two NPC statics as raw ints,
            // MaxMoonLordCountdown first.
            // `NetMessage.cs:1454-1461`: (byte)effect + (int)x + (int)y +
            // (byte)number4 + (short)number5 + (byte)number6.
            Self::SpecialFx(f) => w
                .u8(f.effect)
                .i32(f.x)
                .i32(f.y)
                .u8(f.b4)
                .i16(f.s5)
                .u8(f.b6),
            // No writer arm — bodyless (`DD2Event.cs:636` SendData(114)).
            Self::CrystalInvasionWipe => w,
            // `NetMessage.cs:1466-1468`: the raw (int) countdown.
            Self::CrystalInvasionWait(t) => w.i32(t.time_left),
            // `NetMessage.cs:1469-1476` via `SendPlayerHurt` (`:2598-2605`).
            Self::PlayerHurtV2(h) => h.write_to(w),
            // `NetMessage.cs:1477-1483` via `SendPlayerDeath` (`:2607-2613`).
            Self::PlayerDeathV2(d) => d.write_to(w),
            // `NetMessage.cs:1218-1228` / `QuickStacking.cs:323-330`: int count,
            // the ushort chest indices.
            Self::QuickStackBlocked(b) => {
                let mut w = w.i32(b.chests.len() as i32);
                for chest in &b.chests {
                    w = w.u16(*chest);
                }
                w
            }
            // `NetMessage.cs:1357-1362`: string command, int number, float
            // number2, float number3.
            Self::DevCommands(d) => w.str(&d.command).i32(d.number).f32(d.number2).f32(d.number3),
            // `NetMessage.cs:1548-1550`: one raw (int) UniqueID.
            Self::RemoveRevengeMarker(m) => w.i32(m.unique_id),
            // `NetMessage.cs:1563-1574`: (ushort)npc, (byte)kind; kind 1
            // appends (int)time + (short)fromWho.
            // `NetMessage.cs:1588-1600`: the eight luck fields (the relay
            // reuses the writer case).
            Self::UpdatePlayerLuckFactors(l) => l.write_to(w),
            // `NetMessage.cs:1605-1615`: the 2×3 grid, row-major (ushort)s.
            // `NetMessage.cs:1631-1638`: (byte)source + (byte)variation +
            // the velocity floats + (int)x + (int)y (the relay reuses the
            // writer case).
            // `NetMessage.cs:1548-1550`: the raw (int) marker UniqueID.
            // `NetMessage.cs:1631-1638`: (byte)source + (byte)variation +
            // the velocity floats + (int)x + (int)y.
            Self::LucyPopup(l) => w
                .u8(l.source)
                .u8(l.variation)
                .f32(l.velocity_x)
                .f32(l.velocity_y)
                .i32(l.x)
                .i32(l.y),
            // `NetMessage.cs:1407-1412`: (byte)number, (ushort)number2,
            // number3, number4 — the two floats ride raw (`Utils.cs:1376-1380`).
            // `NetMessage.cs:1469-1476` via `SendPlayerHurt` (`:2598-2605`).
            // `NetMessage.cs:1477-1483` via `SendPlayerDeath` (`:2607-2613`).
            // `NetMessage.cs:1588-1600`: the eight luck fields in writer order.
            // `NetMessage.cs:1675-1678`: (byte)number, (short)number2.
            Self::SpectatePlayer(s) => w.u8(s.player_id).i16(s.target),
            // `NetMessage.cs:1433-1441`: (short)damage + float knockback +
            // (short)x/y/angle/ammo + (byte)owner.
            // `NetMessage.cs:1563-1574`: (ushort)npc, (byte)kind; kind 1
            // appends (int)time + (short)fromWho.
            // `NetMessage.cs:1605-1615`: the 2×3 grid, row-major (ushort)s.
            // `NetMessage.cs:1682-1685`: (byte)npc, (short)damage.
            // `SendData` has no case 162 — the bare id is the whole frame.
            // `NetMessage.cs:1055-1063`: (short)npc, then the netMode == 2
            // answer's string + (int) variation.
            // `NetMessage.cs:1351-1356`: (short)npc, (int)value, float x, y
            // — the host relay carries the accumulated extraValue.
            // `NetMessage.cs:1675-1678`: (byte)number, (short)number2 (the
            // relay reuses the writer case).
            // `NetMessage.cs:1682-1685`: (byte)npc, (short)damage.
            // No writer arm — bodyless (`MessageBuffer.cs:937` TrySendData(129)).
            Self::FinishedConnecting => w,
            // `NetMessage.cs:1620-1626`: (byte)player + bool.
            Self::CountsAsHost(c) => w.u8(c.player_id).bool(c.counts_as_host),
            // `NetMessage.cs:1647-1659`: (byte)kind + the kind's tail.
            Self::ShimmerAction(a) => match *a {
                ShimmerAction::Effect { x, y } => w.u8(0).f32(x).f32(y),
                ShimmerAction::CoinLuck { x, y, amount } => {
                    w.u8(1).f32(x).f32(y).i32(amount)
                }
                ShimmerAction::Unknown(k) => w.u8(k),
            },
            // `NetMessage.cs:1679-1681`: (byte)player only.
            Self::ItemUseSound { player_id } => w.u8(*player_id),
            // `NetMessage.cs:1702-1708`: (short)slot + Vector2 position.
            Self::ItemPosition(p) => w.i16(p.slot).f32(p.x).f32(p.y),
            // `NetMessage.cs:1458-1474` — the shared doll writer (the relay
            // re-derives the tail from the live doll, `MessageBuffer.cs:3938`).
            Self::DisplayDollSync(d) => write_doll_sync(d, w),
            // `NetMessage.cs:1475-1478`: int entityId + (byte)player.
            Self::TileEntityInteraction(t) => w.i32(t.entity_id).u8(t.player_id),
            // `NetMessage.cs:1489-1508` — the folded slot + WriteItem (the
            // relay re-folds the dye flag, `MessageBuffer.cs:4019`).
            Self::HatRackItemSync(h) => h
                .item
                .write_slot(w.u8(h.player_id).i32(h.entity_id).u8(h.wire_slot)),
            // `NetMessage.cs:537-542`: (byte)dayTime + (int)time + sunModY +
            // moonModY (both `short`, `Main.cs:1185`/`:1187`).
            Self::SetTime(t) => w
                .u8(u8::from(t.day_time))
                .i32(t.time)
                .i16(t.sun_mod_y)
                .i16(t.moon_mod_y),
            // `NetMessage.cs:941-952`: (byte)number + zone1..5 + (byte)townNPCs.
            // `NetMessage.cs:964-969`: (byte)number + itemRotation +
            // (short)itemAnimation.
            // `NetMessage.cs:975-978`: (byte)number + (short)number2.
            // `NetMessage.cs:1019-1022`: (byte)number + (byte)number2.
            // `NetMessage.cs:1050-1054`: (byte)number + (ushort)number2 +
            // (int)number3.
            Self::PlayerBuffPvp(b) => w.u8(b.player_id).u16(b.buff_type).i32(b.time),
            // `NetMessage.cs:1087-1090`: (byte)number + (byte)number2.
            Self::SyncDodge(d) => w.u8(d.player_id).u8(d.kind),
            // `NetMessage.cs:1210-1217`: (byte)id + the live stealth float.
            // Returned early above; unreachable through the builder chain.
            _ => unreachable!(),
        };
        w.finish()
    }

    #[deny(unreachable_patterns)]
    pub fn decode(msg_id: u8, r: &mut NetReader) -> Option<Self> {
        Some(match msg_id {
            id::DISCONNECT => Self::Disconnect(NetText::read_from(r)?.into_disconnect_reason()),
            id::PASSWORD_REQUEST => Self::PasswordRequest,
            id::PLAYER_ID => {
                let player_id = r.u8()?;
                let _flag = r.bool()?; // `ServerSpecialFlags[2]`, MessageBuffer.cs:239
                Self::PlayerId { player_id }
            }
            id::PLAYER_INFO => Self::PlayerInfo(PlayerInfo::read_from(r)?),
            id::PLAYER_INVENTORY => {
                let player_id = r.u8()?;
                let slot = r.i16()?;
                let stack = r.i16()?;
                let prefix = r.u8()?;
                let kind = r.i16()?;
                let flags = r.bitsbyte()?;
                Self::Inventory {
                    player_id,
                    slot,
                    item: NetItem {
                        kind,
                        // `MessageBuffer.cs:403`: the reader stores the raw
                        // short; the C# floors `num11 < 0` on the writer only
                        // (`NetMessage.cs:208-213`).
                        stack,
                        prefix,
                        favorited: flags.get(0),
                        blocked: flags.get(1),
                    },
                }
            }
            id::WORLD_INFO => Self::WorldInfo(Box::new(WorldInfo::read_from(r)?)),
            id::STATUS => {
                let max = r.i32()?;
                let text = NetText::read_from(r)?.resolve();
                // `MessageBuffer.cs:928-933`: bits 0/1 are saved in
                // `ServerSpecialFlags` (HideStatusTextPercent / StatusTextHasShadows).
                let flags = r.u8()?;
                Self::Status { text, max, flags }
            }
            id::TILE_BLOCK => Self::TileBlock(Box::new(TileBlock::decode_from(r)?)),
            // `MessageBuffer.cs:942-947` — four (short)s into SectionTileFrame.
            id::TILE_FRAME_SECTION => Self::TileFrameSection(TileFrameSection {
                start_x: r.i16()?,
                start_y: r.i16()?,
                end_x: r.i16()?,
                end_y: r.i16()?,
            }),
            id::SERVER_INFO => Self::ServerInfo(Box::new(ServerInfo::read_from(r)?)),
            id::PLAYER_PLATFORM_INFO => {
                Self::PlayerPlatformInfo(PlayerPlatformInfo::read_from(r)?)
            }
            id::CUSTOM_SERVER_ACK => {
                let ack = r.u7()?;
                Self::CustomServerAck { ack }
            }
            id::UNKNOWN_15 => Self::Unknown15,
            id::SECTION_RANGE => Self::SectionRange(Box::new(SectionRange::decode_from(r)?)),
            id::NET_MODULE => Self::NetModule {
                module: r.u16()?,
                body: r.rest()?.to_vec(),
            },
            id::PROJECTILE => Self::Projectile(Box::new(ProjectileState::read_from(r)?)),
            // `MessageBuffer.cs:1825-1850`: the host relays the kill to the
            // other peers, so the client decoder reads the same key + Vector2.
            id::PROJECTILE_DEAD => Self::ProjectileDead {
                key: r.i32()?,
                x: r.f32()?,
                y: r.f32()?,
            },
            id::NPC_STRIKE => Self::NpcStrike(NpcStrike::read_from(r)?),
            // `MessageBuffer.cs:1819-1824`: no body.
            id::NPC_STRIKE_ACK => Self::NpcStrikeAck,
            id::INITIAL_SPAWN => Self::InitialSpawn,
            id::PING => Self::Ping,
            id::PLAY_LEGACY_SOUND => Self::PlayLegacySound(PlayLegacySound::read_from(r)?),
            id::NPC_KILLED => Self::NpcKilled { npc: r.i16()? },
            id::PROGRESSION_EVENT => Self::ProgressionEvent {
                event_id: r.i16()?,
            },
            // `MessageBuffer.cs:1063-1081`: the active byte is tested `== 1`
            // (`:1070`), anything else deactivates.
            id::PLAYER_ACTIVE => Self::PlayerActive {
                player_id: r.u8()?,
                active: r.u8()? == 1,
            },
            // `MessageBuffer.cs:903-919`: the id byte leads the body.
            id::PLAYER_SPAWN => Self::PlayerSpawn(PlayerSpawn {
                player_id: r.u8()?,
                x: r.i16()?,
                y: r.i16()?,
                respawn_timer: r.i32()?,
                deaths_pve: r.i16()?,
                deaths_pvp: r.i16()?,
                team: r.u8()?,
                spawn_context: r.u8()?,
            }),
            // `MessageBuffer.cs:1097-1111`: (byte)id + (short)statLife +
            // (short)statLifeMax; the read side floors statLifeMax at 20
            // (`:1107-1110`) and derives `dead = statLife <= 0` (`:1111`,
            // the apply arm's job — S1-I-4).
            id::PLAYER_HP => Self::PlayerHp {
                player_id: r.u8()?,
                hp: r.i16()?,
                max_hp: r.i16()?.max(20),
            },
            id::PLAYER_STATE => Self::PlayerState(Box::new(PlayerState::read_from(r)?)),
            id::NPC_INFO => Self::NpcInfo(Box::new(NpcInfo::read_from(r)?)),
            id::ITEM_DROP => Self::ItemState(Box::new(ItemState::read_from(r)?)),
            id::ITEM_DEAD => Self::ItemDead { slot: r.i16()? },
            id::ITEM_OWNER => Self::ItemOwner(Box::new(ItemOwner::read_from(r)?)),
            // AUDIT a14-n01-3: `14`/`18`/`17` (+ `63/64`) decode at their own
            // reference arms above, so a Joined/Left/Time/Edit frame reads
            // back as `PlayerActive`/`SetTime`/`TileEdit`/`TilePaint` — the
            // bodies are byte-identical by construction.
            id::CHEST_ITEM => Self::ChestItem(ChestItem {
                chest: r.i16()?,
                slot: r.u8()?,
                stack: r.i16()?,
                prefix: r.u8()?,
                kind: r.i16()?,
            }),
            // `MessageBuffer.cs:1986-1990` — the client keeps the fifth
            // short (the host's `num35` result index).
            id::CHEST_UPDATES => Self::ChestUpdates(ChestUpdates {
                action: r.u8()?,
                x: r.i16()?,
                y: r.i16()?,
                style: r.i16()?,
                chest: r.i16()?,
            }),
            // `MessageBuffer.cs:3319-3326` — float pair, RGB, int amount.
            id::COMBAT_TEXT_INT => Self::CombatTextInt(CombatTextInt {
                x: r.f32()?,
                y: r.f32()?,
                color: r.rgb()?,
                amount: r.i32()?,
            }),
            id::PLAYER_CHEST => Self::PlayerChest(read_player_chest(r)?),
            id::SIGN_DATA => Self::SignData(read_sign_data(r)?),
            id::PLAYER_BUFFS => Self::PlayerBuffs(PlayerBuffs {
                player_id: r.u8()?,
                buffs: read_terminated_u16(r)?,
            }),
            id::NPC_BUFFS => {
                let npc = r.i16()?;
                let mut buffs = Vec::new();
                loop {
                    let id = r.u16()?;
                    if id == 0 {
                        break;
                    }
                    // `NPC.cs:6205-6209`: `buffType`/`buffTime` are
                    // `new int[NPC.maxBuffs]` with `maxBuffs = 20`; the 21st
                    // pair throws out of `MessageBuffer.cs:2659-2671` and
                    // the frame is dropped, never applied (AUDIT 18/a18-204).
                    if buffs.len() >= crate::npc_buffs::NPC_MAX_BUFFS {
                        return None;
                    }
                    buffs.push((id, r.u16()?));
                }
                Self::NpcBuffs(NpcBuffs { npc, buffs })
            }
            // `MessageBuffer.cs:2614-2622`: (short)npc, then the host
            // answer's string + (int) variation.
            id::UNIQUE_TOWN_NPC_INFO => Self::UniqueTownNpcInfo(UniqueTownNpcInfo {
                npc: r.i16()?,
                info: Some((r.str()?, r.i32()?)),
            }),
            // `MessageBuffer.cs:2911-2914` / `:2931-2934`: short, short,
            // byte, byte.
            id::TILE_PAINT | id::WALL_PAINT => {
                let p = TilePaint {
                    x: r.i16()?,
                    y: r.i16()?,
                    paint: r.u8()?,
                    coat: r.u8()?,
                };
                if msg_id == id::TILE_PAINT {
                    Self::TilePaint(p)
                } else {
                    Self::WallPaint(p)
                }
            }
            // `MessageBuffer.cs:3031-3066`: BitsByte + entity + Vector2 +
            // style + gated extraInfo.
            id::TELEPORT_ENTITY => Self::TeleportEntity(read_teleport_entity(r)?),
            // `MessageBuffer.cs:3120-3121` (case 66): (byte)player + (short)heal.
            id::HEAL_PLAYER => Self::HealPlayer(HealPlayer {
                player_id: r.u8()?,
                heal: r.i16()?,
            }),
            // `MessageBuffer.cs:3184`: short, ushort, short, short.
            id::TEMPORARY_ANIMATION => Self::TemporaryAnimation(TemporaryAnimation {
                animation_type: r.i16()?,
                tile_type: r.u16()?,
                x: r.i16()?,
                y: r.i16()?,
            }),
            // `MessageBuffer.cs:3189`: int, int, sbyte, sbyte.
            id::INVASION_PROGRESS => Self::InvasionProgress(InvasionProgress {
                progress: r.i32()?,
                progress_max: r.i32()?,
                icon: r.i8()?,
                wave: r.i8()?,
            }),
            id::HIT_SWITCH => Self::HitSwitch(HitSwitch {
                x: r.i16()?,
                y: r.i16()?,
            }),
            // `MessageBuffer.cs:1351-1358` / `NetMessage.cs:543-548`: same
            // conditional 4th byte as the C2s arm above; the codec always
            // consumes the writer-required direction byte and the relayed
            // apply layer carries the `InWorld(x, y, 3)` gate.
            id::DOOR_TOGGLE => Self::DoorToggle(DoorToggle {
                action: r.u8()?,
                x: r.i16()?,
                y: r.i16()?,
                direction: r.u8()?,
            }),
            id::PLAYER_CHEST_INDEX => Self::PlayerChestIndex(PlayerChestIndex {
                player_id: r.u8()?,
                chest: r.i16()?,
            }),
            id::CHEST_SIZE => Self::ChestSize(ChestSize {
                chest: r.i16()?,
                size: r.i16()?,
            }),
            id::CHEST_NAME => Self::ChestName(ChestName {
                chest: r.i16()?,
                x: r.i16()?,
                y: r.i16()?,
                name: r.str()?,
            }),
            id::TOGGLE_PVP => Self::TogglePvp(TogglePvp {
                player_id: r.u8()?,
                hostile: r.bool()?,
            }),
            // (35/36 decode at the d96 arms below — keep-one at the g48 merge.)
            id::PLAYER_MANA => Self::PlayerMana(PlayerMana {
                player_id: r.u8()?,
                mana: r.i16()?,
                max_mana: r.i16()?,
            }),
            id::TEAM_CHANGE => Self::TeamChange(TeamChange {
                player_id: r.u8()?,
                team: r.u8()?,
            }),
            // `MessageBuffer.cs:2325-2333`: the C# client accepts `157`
            // through the shared `case 45: case 157:` arm (a C# host
            // broadcasts its own UI team change as 157, `Main.cs:42764-42766`),
            // so decode it as the same `TeamChange` body.
            id::TEAM_CHANGE_FROM_UI => Self::TeamChange(TeamChange {
                player_id: r.u8()?,
                team: r.u8()?,
            }),
            id::NPC_HOUSE => Self::NpcHouse(NpcHouse {
                npc: r.i16()?,
                home_x: r.i16()?,
                home_y: r.i16()?,
                status: r.u8()?,
            }),
            id::TRAVEL_SHOP => {
                // `MessageBuffer.cs:3121-3124`: exactly TravelShopMaxSlots shorts.
                let mut items = Vec::with_capacity(TRAVEL_SHOP_MAX_SLOTS);
                for _ in 0..TRAVEL_SHOP_MAX_SLOTS {
                    items.push(r.i16()?);
                }
                Self::TravelShop(TravelShop { items })
            }
            id::ANGLER_QUEST => Self::AnglerQuest(AnglerQuest {
                quest: r.u8()?,
                finished: r.bool()?,
            }),
            id::REVENGE_MARKER => Self::RevengeMarker(RevengeMarker {
                unique_id: r.i32()?,
                x: r.f32()?,
                y: r.f32()?,
                npc_net_id: r.i32()?,
                npc_hp_percent: r.f32()?,
                npc_type: r.i32()?,
                npc_ai_style: r.i32()?,
                coins_value: r.i32()?,
                base_value: r.f32()?,
                spawned_from_statue: r.bool()?,
            }),
            id::DEAD_PLAYER => Self::DeadPlayer {
                player_id: r.u8()?,
            },
            id::MISC_EVENT_VALUES => Self::MiscEventValue(MiscEventValue {
                kind: r.u8()?,
                value: r.i32()?,
            }),
            // `MessageBuffer.cs:4125-4131`: (ushort)npc, (byte)kind; the
            // kind-1 arm reads (int)time + (short)fromWho.
            id::TAMPER_WITH_NPC => {
                let npc = r.u16()?;
                let kind = r.u8()?;
                let immune = if kind == 1 {
                    Some((r.i32()?, r.i16()?))
                } else {
                    None
                };
                Self::TamperWithNpc(TamperWithNpc { npc, kind, immune })
            }
            // `MessageBuffer.cs:4210-4216`: exactly six (ushort)s, row-major.
            id::CAVERN_MONSTER_TYPES => {
                let mut types = [[0u16; 3]; 2];
                for row in &mut types {
                    for ty in row {
                        *ty = r.u16()?;
                    }
                }
                Self::CavernMonsterTypes(CavernMonsterTypes { types })
            }
            // `MessageBuffer.cs:4410-4411`: (byte)npc, (short)damage.
            id::NPC_DEBUFF_DAMAGE => Self::NpcDebuffDamage(NpcDebuffDamage {
                npc: r.u8()?,
                damage: r.i16()?,
            }),
            // `MessageBuffer.cs:1819-1824`: no body.
            // `MessageBuffer.cs:2614-2622`: (short)npc, then the host
            // answer's string + (int) variation.
            // `MessageBuffer.cs:3444-3447`: (short)npc, (int)value, floats.
            id::NPC_EXTRA_VALUE => Self::NpcExtraValue(NpcExtraValue {
                npc: r.i16()?,
                value: r.i32()?,
                x: r.f32()?,
                y: r.f32()?,
            }),
            id::PROJECTILE_TRACKERS => Self::ProjectileTrackers(ProjectileTrackers {
                player_id: r.u8()?,
                piggy_bank: TrackedProjectileRef {
                    key: r.i32()?,
                    kind: r.i16()?,
                },
                void_lens: TrackedProjectileRef {
                    key: r.i32()?,
                    kind: r.i16()?,
                },
            }),
            id::SYNC_LOADOUT => Self::SyncLoadout(SyncLoadout {
                player_id: r.u8()?,
                loadout: r.u8()?,
                hide_accessory: r.u16()?,
            }),
            id::MISC_DATA_SYNC => Self::MiscDataSync(MiscDataSync {
                player_id: r.u8()?,
                kind: r.u8()?,
            }),
            id::TELEPORT_PLAYER_PORTAL => Self::PlayerPortalTeleport(PlayerPortalTeleport {
                player: r.u8()?,
                color_index: r.i16()?,
                x: r.f32()?,
                y: r.f32()?,
                velocity_x: r.f32()?,
                velocity_y: r.f32()?,
            }),
            id::MINION_REST_TARGET => Self::MinionRestTarget(MinionRestTarget {
                player_id: r.u8()?,
                x: r.f32()?,
                y: r.f32()?,
            }),
            id::MINION_ATTACK_TARGET => Self::MinionAttackTarget(MinionAttackTarget {
                player_id: r.u8()?,
                npc: r.i16()?,
            }),
            id::TOWER_SHIELDS => Self::TowerShields(TowerShields {
                solar: r.u16()?,
                vortex: r.u16()?,
                nebula: r.u16()?,
                stardust: r.u16()?,
            }),
            id::POOF_OF_SMOKE => Self::PoofOfSmoke(PoofOfSmoke { packed: r.u32()? }),
            id::NPC_PORTAL_TELEPORT => Self::NpcPortalTeleport(NpcPortalTeleport {
                npc: r.u16()?,
                color_index: r.i16()?,
                x: r.f32()?,
                y: r.f32()?,
                velocity_x: r.f32()?,
                velocity_y: r.f32()?,
            }),
            id::MOONLORD_COUNTDOWN => Self::MoonlordCountdown(MoonlordCountdown {
                max: r.i32()?,
                countdown: r.i32()?,
            }),
            id::SPECIAL_FX => Self::SpecialFx(SpecialFx {
                effect: r.u8()?,
                x: r.i32()?,
                y: r.i32()?,
                b4: r.u8()?,
                s5: r.i16()?,
                b6: r.u8()?,
            }),
            id::CRYSTAL_INVASION_WIPE => Self::CrystalInvasionWipe,
            id::CRYSTAL_INVASION_WAIT => Self::CrystalInvasionWait(CrystalInvasionWait {
                time_left: r.i32()?,
            }),
            id::REMOVE_REVENGE_MARKER => Self::RemoveRevengeMarker(RemoveRevengeMarker {
                unique_id: r.i32()?,
            }),
            id::LUCY_POPUP => Self::LucyPopup(LucyPopup {
                source: r.u8()?,
                variation: r.u8()?,
                velocity_x: r.f32()?,
                velocity_y: r.f32()?,
                x: r.i32()?,
                y: r.i32()?,
            }),
            // `MessageBuffer.cs:1342-1350`: byte == 1 day flag + int + 2 shorts.
            id::SET_TIME => Self::SetTime(SetTime {
                day_time: r.u8()? == 1,
                time: r.i32()?,
                sun_mod_y: r.i16()?,
                moon_mod_y: r.i16()?,
            }),
            // ---- S1-I-1 wave B ----
            // (`11 TILE_FRAME_SECTION` decodes at the d89 arm above — keep-one.)
            // ---- S1-I-1 wave B ----
            // `MessageBuffer.cs:898`: four ReadInt16.
            id::TILE_EDIT => Self::TileEdit(TileEdit {
                kind: r.u8()?,
                x: r.i16()?,
                y: r.i16()?,
                value: r.i16()?,
                style: r.u8()?,
            }),
            id::TILE_PICKING => Self::TilePicking(TilePicking {
                player_id: r.u8()?,
                x: r.i16()?,
                y: r.i16()?,
                damage: r.u8()?,
            }),
            // `MessageBuffer.cs:4453`: one byte, then Spawn(TeamSwap).
            id::EXTRA_SPAWN_LOADED => Self::ExtraSpawnLoaded {
                player_id: r.u8()?,
            },

            // `MessageBuffer.cs:3795-3797` — type, count, player.
            id::MASS_WIRE_OPERATION_PAY => Self::MassWireOperationPay(MassWireOperationPay {
                item_type: r.i16()?,
                count: r.i16()?,
                player: r.u8()?,
            }),

            // `MessageBuffer.cs:2162-2167`: (byte)id + (short)amount.
            id::PLAYER_HEAL => Self::PlayerHeal(PlayerHeal {
                player_id: r.u8()?,
                amount: r.i16()?,
            }),
            // `MessageBuffer.cs:2258-2263`: (byte)id + (short)talkNPC.
            id::TALK_NPC => Self::TalkNpc(TalkNpc {
                player_id: r.u8()?,
                npc: r.i16()?,
            }),
            // `MessageBuffer.cs:2180-2192`: (byte)id + zone1..5 + townNPCs.
            id::PLAYER_ZONE => Self::PlayerZone(PlayerZone {
                player_id: r.u8()?,
                zone1: r.bitsbyte()?,
                zone2: r.bitsbyte()?,
                zone3: r.bitsbyte()?,
                zone4: r.bitsbyte()?,
                zone5: r.bitsbyte()?,
                town_npcs: r.u8()?,
            }),
            // `MessageBuffer.cs:2344-2354`: (byte)id + float + (short) + (short).
            id::ITEM_ANIM => Self::ItemAnim(ItemAnim {
                player_id: r.u8()?,
                rotation: r.f32()?,
                animation: r.i16()?,
                animation_max: r.i16()?,
            }),
            // `MessageBuffer.cs:2309-2314`: (byte)id + (short)amount.
            id::MANA_EFFECT => Self::ManaEffect(ManaEffect {
                player_id: r.u8()?,
                amount: r.i16()?,
            }),
            // `MessageBuffer.cs:2634-2636`: three ReadByte, good→evil→blood.
            id::WORLD_EVIL_BYTES => Self::WorldEvilBytes(WorldEvilBytes {
                good: r.u8()?,
                evil: r.u8()?,
                blood: r.u8()?,
            }),
            // `MessageBuffer.cs:2641-2646` — the shared read.
            id::INSTRUMENT_SOUND => Self::InstrumentSound(InstrumentSound {
                player_id: r.u8()?,
                pitch: r.f32()?,
            }),
            // `MessageBuffer.cs:3250-3262` — the shared quest/golf read.
            id::QUESTS_COUNT_SYNC => Self::QuestsCountSync(QuestsCountSync {
                player_id: r.u8()?,
                angler_quests_finished: r.i32()?,
                golfer_score: r.i32()?,
            }),
            // `MessageBuffer.cs:3248-3253`: byte + float.
            id::PLAYER_STEALTH => Self::PlayerStealth(PlayerStealth {
                player_id: r.u8()?,
                stealth: r.f32()?,
            }),
            // `MessageBuffer.cs:3654-3656`: (byte)id, (ushort)buffType,
            // ReadVector2 (two raw floats, `Utils.cs:1392-1395`).
            id::NEBULA_LEVELUP_REQUEST => Self::NebulaLevelupRequest(NebulaLevelupRequest {
                player_id: r.u8()?,
                buff_type: r.u16()?,
                x: r.f32()?,
                y: r.f32()?,
            }),
            // `MessageBuffer.cs:3194-3200` — the shared placement read.
            id::PLACE_OBJECT => Self::PlaceObject(PlaceObject {
                x: r.i16()?,
                y: r.i16()?,
                kind: r.i16()?,
                style: r.i16()?,
                alternative: r.u8()?,
                random: r.i8()?,
                direction: r.bool()?,
            }),
            // `MessageBuffer.cs:4483-4490` — the ignore group: bare frames.
            id::UNKNOWN_44 => Self::Unknown44,
            id::UNKNOWN_67 => Self::Unknown67,
            // `MessageBuffer.cs:2482-2487` — the shared liquid read.
            id::LIQUID_UPDATE => Self::LiquidUpdate(LiquidUpdate {
                x: r.i16()?,
                y: r.i16()?,
                liquid: r.u8()?,
                liquid_type: r.u8()?,
            }),
            // `MessageBuffer.cs:2533-2535` — the shared lock read.
            id::LOCK_AND_UNLOCK => Self::LockAndUnlock(LockAndUnlock {
                action: r.u8()?,
                x: r.i16()?,
                y: r.i16()?,
            }),
            // `MessageBuffer.cs:4060-4064`: the host relays the cup landing to
            // the other peers — owner, x, y, hits, type.
            id::GOLF_BALL_IN_CUP => Self::GolfBallInCup(GolfBallInCup {
                owner: r.u8()?,
                x: r.u16()?,
                y: r.u16()?,
                hits: r.u16()?,
                ball_type: r.u16()?,
            }),
            // `MessageBuffer.cs:3235-3242` — float pair, RGB, NetworkText.
            id::COMBAT_TEXT_STRING => Self::CombatTextString(CombatTextString {
                x: r.f32()?,
                y: r.f32()?,
                color: r.rgb()?,
                text: NetText::read_from(r)?,
            }),
            // `MessageBuffer.cs:3248-3253` — byte id + ReadSingle stealth.
            // `MessageBuffer.cs:3444-3447`: (short)npc, (int)value, two
            // ReadSingles (the writer's number3/number4 are floats).
            // `MessageBuffer.cs:3366-3386`: int id, bool present; absent
            // removes the entity, present calls `TileEntity.Read` on the
            // remainder (`:3382`). A present flag with an EMPTY record throws
            // in `Read` and `NetMessage.cs:2676-2679` drops the frame — it
            // must never alias the removal shape (AUDIT 18/a18-222).
            id::TILE_ENTITY_SHARING => {
                let id = r.i32()?;
                let present = r.bool()?;
                if !present {
                    Self::TileEntitySharing(TileEntitySharing { id, record: Vec::new() })
                } else {
                    let record = r.rest()?;
                    if record.is_empty() {
                        return None;
                    }
                    Self::TileEntitySharing(TileEntitySharing {
                        id,
                        record: record.to_vec(),
                    })
                }
            }
            // `MessageBuffer.cs:3306-3376` — the gated inner-stat reads.
            id::ITEM_TWEAKER => Self::ItemTweaker(ItemTweaker::read_from(r)?),
            // `MessageBuffer.cs:1445-1493` — the shared 21/90 body.
            id::SPAWN_INSTANCED_ITEM => {
                Self::SpawnInstancedItem(Box::new(ItemState::read_from(r)?))
            }
            // `MessageBuffer.cs:3486-3516`: int id + byte kind; 255 removes
            // and reads nothing else. The anchor payload is per kind —
            // ReadUInt16 (0) / ReadByte (1) / ReadInt32 (2) / nothing (3+) —
            // then ReadUInt16 lifeTime and ReadByte emote. There is no
            // metadata tail (AUDIT a14-g06-4 / a14-n08-2 / a14-n08-3 /
            // a14-n10-3).
            id::EMOTE_BUBBLE => {
                let id = r.i32()?;
                let anchor_kind = r.u8()?;
                if anchor_kind == 255 {
                    Self::EmoteBubble(EmoteBubble::removal(id))
                } else {
                    let anchor_index: u32 = match anchor_kind {
                        0 => r.u16()? as u32,
                        1 => r.u8()? as u32,
                        // The full 32-bit `ProjectileKey` (`MessageBuffer.cs:3506-3508`).
                        2 => r.i32()? as u32,
                        _ => 0,
                    };
                    let life_time = r.u16()?;
                    let emote = r.u8()?;
                    Self::EmoteBubble(EmoteBubble {
                        id,
                        anchor_kind,
                        anchor_index,
                        life_time,
                        emote: emote as i32,
                        metadata: 0,
                    })
                }
            }
            // `MessageBuffer.cs:3540-3548` — byte player, short color, dest
            // Vector2, live-velocity Vector2.
            // `MessageBuffer.cs:3572-3577` — byte player + ReadVector2.
            // `MessageBuffer.cs:3586-3591` — byte player + (short) target.
            // `MessageBuffer.cs:3614-3617` — the four ushorts in order.
            // `MessageBuffer.cs:3600-3604` — ushort npc, short color, dest
            // Vector2, live-velocity Vector2.
            // `MessageBuffer.cs:3654-3656` — byte picker, ushort buffType,
            // the picker-centre Vector2.
            // `MessageBuffer.cs:3711-3712` — the two raw ints, Max first.
            // `MessageBuffer.cs:3815-3820` — byte slot, short type, short
            // stack, byte prefix, int value, the buyOnce BitsByte.
            // `MessageBuffer.cs:3811-3831` — the reader shape (11 body bytes:
            // short stack `:3817`); the C# writer's 13-byte float stack
            // (`NetMessage.cs:1420`) is accepted too, by remaining length.
            id::SHOP_OVERRIDE => {
                let slot = r.u8()?;
                let kind = r.i16()?;
                let stack = if r.remaining() >= 10 {
                    r.f32()? as i16
                } else {
                    r.i16()?
                };
                let prefix = r.u8()?;
                let value = r.i32()?;
                let flags = r.bitsbyte()?;
                Self::ShopOverride(ShopOverride {
                    slot,
                    kind,
                    stack,
                    prefix,
                    value,
                    buy_once: flags.get(0),
                })
            }
            // `MessageBuffer.cs:3747` — the packed HalfVector2 uint.
            // `MessageBuffer.cs:3755` — RGB, NetworkText, short width limit.
            id::SMART_TEXT => Self::SmartText(SmartText {
                color: r.rgb()?,
                text: NetText::read_from(r)?,
                width_limit: r.i16()?,
            }),
            // `MessageBuffer.cs:3761-3767` — short damage, float knockback,
            // short x/y/angle/ammo, byte owner.
            id::WIRED_CANNON_SHOT => Self::WiredCannonShot(WiredCannonShot {
                damage: r.i16()?,
                knockback: r.f32()?,
                x: r.i16()?,
                y: r.i16()?,
                angle: r.i16()?,
                ammo: r.i16()?,
                owner: r.u8()?,
            }),
            // `MessageBuffer.cs:3917-3924` — byte effect, int x/y, byte b4,
            // short s5, byte b6.
            // `MessageBuffer.cs:3486-3516`: int id + byte kind; 255 removes
            // and reads nothing else. The metadata gate tests the READ byte
            // (`num247 < 0`) — a byte is never negative, so the tail is dead
            // here even when the writer sent it (`emote < 0`); the port keeps
            // that verbatim (the decoded metadata is always 0).
            // `MessageBuffer.cs:2162-2167`: (byte)id + (short)amount.
            // `MessageBuffer.cs:3855-3860` — no body.
            // `MessageBuffer.cs:3864` — the raw (int) countdown.
            // `MessageBuffer.cs:3869-3878`: the direction byte minus 1, the
            // crit/pvp BitsByte, the sbyte cooldown counter.
            id::PLAYER_HURT_V2 => Self::PlayerHurtV2(PlayerHurtV2::read_from(r)?),
            // `MessageBuffer.cs:3889-3897`: the direction byte minus 1, the
            // pvp-only BitsByte — no cooldown sbyte follows.
            id::PLAYER_DEATH_V2 => Self::PlayerDeathV2(PlayerDeathV2::read_from(r)?),
            // `MessageBuffer.cs:4272-4280` (case 134): the eight luck fields in reader order.
            id::UPDATE_PLAYER_LUCK_FACTORS => {
                Self::UpdatePlayerLuckFactors(UpdatePlayerLuckFactors::read_from(r)?)
            }
            // `MessageBuffer.cs:4363-4368`: (byte)player, (short)target.
            id::SPECTATE_PLAYER => Self::SpectatePlayer(SpectatePlayer {
                player_id: r.u8()?,
                target: r.i16()?,
            }),
            // `MessageBuffer.cs:4488` — the deprecated ignore group, no body.
            id::UNUSED_83 => Self::Unused83,
            // `MessageBuffer.cs:3269` / `QuickStacking.cs:332-341`: int count,
            // the ushort chest indices.
            id::QUICK_STACK_CHESTS => {
                let n = r.i32()?;
                if n < 0 {
                    return None;
                }
                // `ReadBlockedChestList` (`QuickStacking.cs:332-341`) does not
                // bound the count; keep the loop (a truncated body still
                // returns None), but never pre-allocate from the untrusted wire
                // count — each entry is a 2-byte `ushort`, so at most
                // `remaining / 2` can actually arrive.
                let cap = (n as usize).min((r.remaining() / 2).min(1 << 16));
                let mut chests = Vec::with_capacity(cap);
                for _ in 0..n {
                    chests.push(r.u16()?);
                }
                Self::QuickStackBlocked(QuickStackBlocked { chests })
            }
            // `MessageBuffer.cs:3465-3468`: string command, int number, float
            // number2, float number3 (the reader consumes all four).
            id::DEV_COMMANDS => Self::DevCommands(DevCommands {
                command: r.str()?,
                number: r.i32()?,
                number2: r.f32()?,
                number3: r.f32()?,
            }),
            // `MessageBuffer.cs:4051`: one raw (int) UniqueID.
            // `MessageBuffer.cs:4125-4131`: (ushort)npc, (byte)kind; kind 1
            // appends (int)time + (short)fromWho.
            // `MessageBuffer.cs:4272-4280` (case 134): the eight luck fields.
            // `MessageBuffer.cs:4210-4216`: exactly six (ushort)s, row-major.
            // `MessageBuffer.cs:4267-4271`: source, variation, velocity
            // floats, then the position ints.
            // `MessageBuffer.cs:4363-4368`: (byte)player, (short)target.
            // `MessageBuffer.cs:4410-4411`: (byte)npc, (short)damage.
            // `MessageBuffer.cs:4075-4085`: no body.
            id::FINISHED_CONNECTING => Self::FinishedConnecting,
            // `MessageBuffer.cs:4233-4234`: (byte)player + bool.
            id::COUNTS_AS_HOST => Self::CountsAsHost(CountsAsHost {
                player_id: r.u8()?,
                counts_as_host: r.bool()?,
            }),
            // `MessageBuffer.cs:4313-4325`: (byte)kind + the kind's tail.
            id::SHIMMER_ACTIONS => Self::ShimmerAction(match r.u8()? {
                0 => ShimmerAction::Effect {
                    x: r.f32()?,
                    y: r.f32()?,
                },
                1 => ShimmerAction::CoinLuck {
                    x: r.f32()?,
                    y: r.f32()?,
                    amount: r.i32()?,
                },
                k => ShimmerAction::Unknown(k),
            }),
            // `MessageBuffer.cs:4388`: (byte)player.
            id::ITEM_USE_SOUND => Self::ItemUseSound {
                player_id: r.u8()?,
            },
            // `MessageBuffer.cs:4466-4467`: (short)slot + Vector2.
            id::ITEM_POSITION => Self::ItemPosition(ItemPosition {
                slot: r.i16()?,
                x: r.f32()?,
                y: r.f32()?,
            }),
            // `MessageBuffer.cs:4023-4044` (case 121) — the shared doll read.
            id::TE_DISPLAY_DOLL_SYNC => Self::DisplayDollSync(read_doll_sync(r)?),
            // `MessageBuffer.cs:3944-3945`: ReadInt32 + ReadByte.
            id::TE_INTERACTION_REQUEST => Self::TileEntityInteraction(TileEntityInteraction {
                entity_id: r.i32()?,
                player_id: r.u8()?,
            }),
            // `MessageBuffer.cs:3997-4016`: byte + int + byte slot + the
            // 5-byte WriteItem tail (the refusal path reads int+byte, the
            // same width).
            id::TE_HAT_RACK_ITEM_SYNC => Self::HatRackItemSync(HatRackItemSync {
                player_id: r.u8()?,
                entity_id: r.i32()?,
                wire_slot: r.u8()?,
                item: TeItem::read_slot(r)?,
            }),
            // `25/26/44/67/83/93` — the reader's ignore group reads nothing
            // (`MessageBuffer.cs:4643-4650`); bare frames decode.
            id::UNUSED_25 => Self::Unused25,
            id::UNUSED_26 => Self::Unused26,
            // `MessageID.cs:200` — 93's canonical name (one id, one variant).
            id::SOCIAL_HANDSHAKE => Self::SocialHandshake,
            // `MessageBuffer.cs:2234-2236` / `:2409-2412` — the shared
            // reader reads the same shapes on both sides.
            id::RELEASE_ITEM_OWNERSHIP => Self::ReleaseItemOwnership(ReleaseItemOwnership {
                slot: r.i16()?,
                force_assign_to_server: r.bool()?,
            }),
            // `MessageBuffer.cs:1342-1350`: byte == 1 day flag + int + 2 shorts.
            // `MessageBuffer.cs:2484-2489`: two bytes.
            // `MessageBuffer.cs:2596-2598`: byte + ushort + int.
            id::ADD_PLAYER_BUFF_PVP => Self::PlayerBuffPvp(PlayerBuffPvp {
                player_id: r.u8()?,
                buff_type: r.u16()?,
                time: r.i32()?,
            }),
            // `MessageBuffer.cs:2963-2964` (case 62): two bytes.
            id::SYNC_DODGE => Self::SyncDodge(SyncDodge {
                player_id: r.u8()?,
                kind: r.u8()?,
            }),
            // `MessageBuffer.cs:4060-4064` — owner, x, y, hits, type.
            // `MessageBuffer.cs:3795-3797` — type, count, player.
            // `MessageBuffer.cs:3654-3656`: (byte)id, (ushort)buffType,
            // ReadVector2 (two raw floats, `Utils.cs:1392-1395`).
            // `MessageBuffer.cs:3869-3878`: the direction byte minus 1, the
            // crit/pvp BitsByte, the sbyte cooldown counter.
            // `MessageBuffer.cs:3889-3897`: the direction byte minus 1, the
            // pvp-only BitsByte — no cooldown sbyte follows.
            // `MessageBuffer.cs:4272-4280` (case 134): the eight luck fields in reader order.
            // `MessageBuffer.cs:4363-4368`: (byte)player, (short)target.
            // `MessageBuffer.cs:4008-4022`: (byte)player, (byte)emoteId — the
            // C# reader consumes both bytes in every netMode and only creates
            // the bubble when `Main.netMode == 2` (the client ignores it).
            id::EMOJI => Self::Emoji(Emoji {
                player_id: r.u8()?,
                emote_id: r.u8()?,
            }),
            _ => return None,
        })
    }
}
/// The tile kinds the C# save-compression refuses to batch
/// (`TileID.Sets.AllowsSaveCompressionBatching`, `ID/TileID.cs:155`).
const NO_BATCH: [u16; 4] = [520, 423, 723, 724];

/// One tile's synced state, flattened out of the port's `Tile` (12 packed
/// bytes), the sparse `extras` byte and the wire side-table. The field set is
/// the C# compressor's written fields (`NetMessage.cs:1952-2168`) mapped
/// onto the port's storage. `frame_important` is derived from the static
/// `Main.tileFrameImportant` table (`NetMessage.cs:2192`) so the codec can
/// apply the `frameX/Y` gate — it is not a wire byte. `wall_frame` is local
/// render state only: the C# never writes it in the tile block (the wire
/// carries only the wall id + gated colour, `NetMessage.cs:2096-2106`).
/// Both are documented in `docs/ANALYSIS.md`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TileRecord {
    pub active: bool,
    pub kind: u16,
    /// Only meaningful when `frame_important` (the C#'s
    /// `Main.tileFrameImportant[type]` gate).
    pub frame_important: bool,
    pub frame_x: i16,
    pub frame_y: i16,
    pub wall: u16,
    pub wall_frame: u8,
    pub liquid: u8,
    /// 0 water, 1 lava, 2 honey, 3 shimmer (`Tile.cs:65-68`).
    pub liquid_kind: u8,
    pub half_brick: bool,
    pub slope: u8,
    pub actuator: bool,
    pub inactive: bool,
    /// Block paint 0..31 (the C#'s `color()` / the port's `meta` high bits).
    pub paint: u8,
    /// Wall paint 0..31 (the port's `extras` low bits).
    pub wall_paint: u8,
    /// `20 SectionRange` presence bits (`bitsByte22[2]`, `bitsByte22[3]`,
    /// `flag9`): C# assigns the byte whenever the bit is set, even a zero
    /// (clearing stale paint / wall colour / liquid type,
    /// `MessageBuffer.cs:1437-1444`, `:1483-1487`). The `10 TileBlock` path
    /// applies every field unconditionally and leaves these false.
    pub paint_set: bool,
    pub wall_paint_set: bool,
    pub liquid_set: bool,
    /// Bit 0 red, 1 blue, 2 green, 3 yellow (`World::wires`).
    pub wires: u8,
    pub invisible_block: bool,
    pub invisible_wall: bool,
    pub fullbright_block: bool,
    pub fullbright_wall: bool,
}

impl TileRecord {
    /// `Tile.isTheSameAs` (`Tile.cs:155-200`): the C# compressor's RLE
    /// equality (`NetMessage.cs:2036`). `wall_frame` is render-only state
    /// (`bTileHeader2`/low `bTileHeader3`) and never compared; `kind` only
    /// when active; `frame_x/frame_y` only for an active frame-important
    /// kind (`Main.tileFrameImportant`, the same static table
    /// `write_into`/`read_record` use); `liquid_kind` only while `liquid != 0`
    /// (`bTileHeader` is skipped in the `liquid == 0` arm, `Tile.cs:180-194`).
    fn is_the_same_as(&self, other: &TileRecord) -> bool {
        // `sTileHeader` (`Tile.cs:161-164`): active, colour, inActive, the
        // three wires, half-brick, actuator, slope, fullbrightWall.
        if self.active != other.active
            || self.paint != other.paint
            || self.inactive != other.inactive
            || self.wires != other.wires
            || self.half_brick != other.half_brick
            || self.slope != other.slope
            || self.actuator != other.actuator
            || self.fullbright_wall != other.fullbright_wall
        {
            return false;
        }
        if self.active {
            if self.kind != other.kind {
                return false;
            }
            if tr_core::tileobject::frame_important(self.kind)
                && (self.frame_x != other.frame_x || self.frame_y != other.frame_y)
            {
                return false;
            }
        }
        if self.wall != other.wall || self.liquid != other.liquid {
            return false;
        }
        // `wallColor()` is always compared; `bTileHeader`'s liquid bits only
        // when there is liquid; `wire4` is already in `wires`.
        if self.wall_paint != other.wall_paint {
            return false;
        }
        if self.liquid != 0 && self.liquid_kind != other.liquid_kind {
            return false;
        }
        self.invisible_block == other.invisible_block
            && self.invisible_wall == other.invisible_wall
            && self.fullbright_block == other.fullbright_block
            && self.fullbright_wall == other.fullbright_wall
    }

    /// `b` (the always-present flag byte, `NetMessage.cs:1944`).
    fn flags_b(&self) -> u8 {
        let mut b = 0u8;
        if self.active {
            b |= 0x02;
            // `NetMessage.cs:2067-2077`: the high-type bit rides inside the
            // `active()` arm only (an inactive tile keeps no type byte).
            if self.kind > 255 {
                b |= 0x20;
            }
        }
        if self.wall != 0 {
            b |= 0x04;
        }
        if self.liquid != 0 {
            // `NetMessage.cs:2110-2118`: water 0x08, lava 0x10, honey 0x18,
            // shimmer 0x08 + the b3 bit7 marker (NOT 0x18 — that would decode
            // as honey, and 0x10 as lava).
            b |= match self.liquid_kind {
                1 => 0x10,
                2 => 0x18,
                _ => 0x08,
            };
        }
        b
    }

    /// `b2` — wires and the shape code.
    fn flags_b2(&self) -> u8 {
        let mut b = 0u8;
        if self.wires & 1 != 0 {
            b |= 0x02;
        }
        if self.wires & 2 != 0 {
            b |= 0x04;
        }
        if self.wires & 4 != 0 {
            b |= 0x08;
        }
        if self.half_brick {
            b |= 0x10;
        } else if self.slope != 0 {
            b |= (self.slope + 1) << 4;
        }
        b
    }

    /// `b3` — actuator, colours, wire4, the wall high byte and shimmer. The
    /// colour bits are only set where the C# emits them: the block colour
    /// inside the `active` arm and the wall colour inside the `wall != 0`
    /// arm (`NetMessage.cs:2089-2106`, F4).
    fn flags_b3(&self) -> u8 {
        let mut b = 0u8;
        if self.actuator {
            b |= 0x02;
        }
        if self.inactive {
            b |= 0x04;
        }
        if self.active && self.paint != 0 {
            b |= 0x08;
        }
        if self.wall != 0 && self.wall_paint != 0 {
            b |= 0x10;
        }
        if self.wires & 8 != 0 {
            b |= 0x20;
        }
        if self.wall > 255 {
            b |= 0x40;
        }
        if self.liquid != 0 && self.liquid_kind == 3 {
            b |= 0x80;
        }
        b
    }

    /// `b4` — the invisible/fullbright quad (`NetMessage.cs:2153-2168`). The
    /// C# leaves bit 0 unused; the `frameX/frameY` pair is gated by the
    /// global `Main.tileFrameImportant[]` table (`NetMessage.cs:2192` /
    /// `MessageBuffer.cs:1397`), so nothing rides here for it (F1).
    fn flags_b4(&self) -> u8 {
        let mut b = 0u8;
        if self.invisible_block {
            b |= 0x02;
        }
        if self.invisible_wall {
            b |= 0x04;
        }
        if self.fullbright_block {
            b |= 0x08;
        }
        if self.fullbright_wall {
            b |= 0x10;
        }
        b
    }

    /// Writes one record: the nested flag bytes, the payload in the C#'s
    /// order and the trailing repeat count (`NetMessage.cs:1945`,
    /// `:2206-2207`).
    fn write_into(&self, out: &mut Vec<u8>, repeat: u32) {
        // The nested presence bits are set bottom-up, exactly as the C# does
        // (`NetMessage.cs:2169-2187`): b4 != 0 sets b3's bit 0, b3 != 0 sets
        // b2's bit 0, b2 != 0 sets b's bit 0 — otherwise a lone b3 (a wall
        // high byte, say) would never reach the wire.
        let mut b = self.flags_b();
        let mut b2 = self.flags_b2();
        let mut b3 = self.flags_b3();
        let b4 = self.flags_b4();
        if b4 != 0 {
            b3 |= 0x01;
        }
        if b3 != 0 {
            b2 |= 0x01;
        }
        if b2 != 0 {
            b |= 0x01;
        }
        if repeat > 255 {
            b |= 0x80;
        } else if repeat > 0 {
            b |= 0x40;
        }
        out.push(b);
        if b & 0x01 != 0 {
            out.push(b2);
        }
        if b2 & 0x01 != 0 {
            out.push(b3);
        }
        if b3 & 0x01 != 0 {
            out.push(b4);
        }
        // `Main.tileFrameImportant[type]` is the static boot table
        // (`NetMessage.cs:2192`): the pair's presence is never a wire flag.
        let frame_important = tr_core::tileobject::frame_important(self.kind);
        if self.active {
            out.push((self.kind & 0xFF) as u8);
            if self.kind > 255 {
                out.push((self.kind >> 8) as u8);
            }
            if frame_important {
                out.extend_from_slice(&self.frame_x.to_le_bytes());
                out.extend_from_slice(&self.frame_y.to_le_bytes());
            }
        }
        // `NetMessage.cs:2089-2094`: the colour rides inside `active`.
        if self.active && self.paint != 0 {
            out.push(self.paint);
        }
        if self.wall != 0 {
            // `NetMessage.cs:2096-2106` — only the wall id and the gated
            // colour; the C# has no wall-frame byte on the wire (L7-4).
            out.push((self.wall & 0xFF) as u8);
        }
        // `NetMessage.cs:2101-2106`: the wall colour rides inside `wall != 0`.
        if self.wall != 0 && self.wall_paint != 0 {
            out.push(self.wall_paint);
        }
        if self.liquid != 0 {
            out.push(self.liquid);
        }
        if self.wall > 255 {
            out.push((self.wall >> 8) as u8);
        }
        if repeat > 0 {
            if repeat <= 255 {
                out.push(repeat as u8);
            } else {
                out.extend_from_slice(&(repeat as u16).to_le_bytes());
            }
        }
    }
}

/// One chest trailer entry (`NetMessage.cs:2208-2216`): the `Main.chest`
/// slot, the anchor and the name. The contents travel via `31/32` on open,
/// exactly like the C#.
#[derive(Clone, Debug, PartialEq)]
pub struct BlockChest {
    pub index: i16,
    pub x: i16,
    pub y: i16,
    pub name: String,
}

/// One sign trailer entry (`NetMessage.cs:2217-2225`): the `Main.sign` slot,
/// the anchor and the text.
#[derive(Clone, Debug, PartialEq)]
pub struct BlockSign {
    pub index: i16,
    pub x: i16,
    pub y: i16,
    pub text: String,
}

/// One section's tile snapshot — the C#'s `CompressTileBlock` body
/// (`NetMessage.cs:1895-1904`: a raw-deflate stream with the rectangle
/// header, then the records, then the chest/sign/TE trailer `:2208-2230`).
#[derive(Clone, Debug, PartialEq)]
pub struct TileBlock {
    pub x: i32,
    pub y: i32,
    pub w: i16,
    pub h: i16,
    /// Exactly `w * h` records, row-major y-outer/x-inner.
    pub records: Vec<TileRecord>,
    /// The section's chest names (L7-3).
    pub chests: Vec<BlockChest>,
    /// The section's sign texts (L7-3).
    pub signs: Vec<BlockSign>,
    /// The section's tile entities, save-form (`TileEntity.Write`,
    /// `NetMessage.cs:2226-2230`).
    pub tile_entities: Vec<tr_core::tile_entities::TileEntity>,
}

/// Upper bound on the decompressed inner body of a `10 TileBlock`: a full
/// 200x150 section is at most 30 000 records of <= 17 bytes (~510 KB) plus its
/// chest/sign/TE trailer. The C# `DecompressTileBlock` reads the DeflateStream
/// incrementally (`NetMessage.cs:2355-2369`) and never inflates more than the
/// parser consumes; capping the port's `read_to_end` keeps a decompression
/// bomb (a tiny blob expanding to gigabytes) from exhausting memory
/// (AUDIT 18/a18-100).
const MAX_TILE_BLOCK_INNER: usize = 8 << 20;

impl TileBlock {
    /// Builds the wire frame `[u16 len][u8 10][deflate blob]`.
    ///
    /// An over-cap body is a logged drop returning an empty frame, matching
    /// `SendData`'s `Maximum packet length exceeded` throw
    /// (`NetMessage.cs:1782-1786`) caught by `TrySendData` (`:70-81`) and
    /// `SendSection`'s try/catch (`:2852-2870`): the packet is never sent, the
    /// process keeps running, and no wrapped `u16` length header is emitted
    /// (AUDIT 18/a18-082).
    pub fn frame(&self) -> Vec<u8> {
        let mut inner: Vec<u8> = Vec::new();
        inner.extend_from_slice(&self.x.to_le_bytes());
        inner.extend_from_slice(&self.y.to_le_bytes());
        inner.extend_from_slice(&self.w.to_le_bytes());
        inner.extend_from_slice(&self.h.to_le_bytes());
        // The run-length batching: a run continues while the next record is
        // `isTheSameAs` the run head AND the CANDIDATE tile's type is
        // batchable (`tile2.isTheSameAs(tile) && AllowsSaveCompressionBatching
        // [tile2.type]`, `NetMessage.cs:2036`; AUDIT 18/a18-216/a18-270).
        let mut i = 0usize;
        while i < self.records.len() {
            let rec = self.records[i];
            let mut run = 1usize;
            while i + run < self.records.len() {
                let next = &self.records[i + run];
                if !next.is_the_same_as(&rec) || NO_BATCH.contains(&next.kind) {
                    break;
                }
                run += 1;
            }
            rec.write_into(&mut inner, (run - 1) as u32);
            i += run;
        }
        // The chest/sign/TE trailer (`NetMessage.cs:2208-2230`, L7-3).
        inner.extend_from_slice(&(self.chests.len() as i16).to_le_bytes());
        for c in &self.chests {
            inner.extend_from_slice(&c.index.to_le_bytes());
            inner.extend_from_slice(&c.x.to_le_bytes());
            inner.extend_from_slice(&c.y.to_le_bytes());
            write_cs_string(&mut inner, &c.name);
        }
        inner.extend_from_slice(&(self.signs.len() as i16).to_le_bytes());
        for s in &self.signs {
            inner.extend_from_slice(&s.index.to_le_bytes());
            inner.extend_from_slice(&s.x.to_le_bytes());
            inner.extend_from_slice(&s.y.to_le_bytes());
            write_cs_string(&mut inner, &s.text);
        }
        inner.extend_from_slice(&(self.tile_entities.len() as i16).to_le_bytes());
        for e in &self.tile_entities {
            // `TileEntity.Write(writer, ent)` (`:2229`) — the C# SAVE form
            // (type+id+x+y then `WriteExtraData(..., networkSend:false)`),
            // matching `TileEntity::read_cs_save` on the client (R-L7-3).
            let mut tw = tr_core::binio::Writer::new();
            e.write_cs_save(&mut tw);
            inner.extend_from_slice(&tw.into_inner());
        }
        let mut enc = DeflateEncoder::new(Vec::new(), Compression::fast());
        let _ = enc.write_all(&inner);
        let blob = enc.finish().unwrap_or_default();
        let total = 2 + 1 + blob.len();
        if total > MAX_PACKET {
            // `NetMessage.cs:1782-1786`: `SendData` throws
            // `Maximum packet length exceeded`; `TrySendData` (`:70-81`) and
            // `SendSection` (`:2852-2870`) catch it and drop the packet. Same
            // logged drop as `NetWriter::finish` — an empty frame the writer
            // skips, never a truncated header.
            log::error!(
                "net: tile block over {MAX_PACKET} bytes ({total}); dropped \
                 (Maximum packet length exceeded)"
            );
            return Vec::new();
        }
        let mut frame = Vec::with_capacity(total);
        frame.extend_from_slice(&(total as u16).to_le_bytes());
        frame.push(id::TILE_BLOCK);
        frame.extend_from_slice(&blob);
        frame
    }

    /// Parses a `10` body (the reader threads strip the length+id already).
    pub fn decode_from(r: &mut NetReader) -> Option<Self> {
        // The trailer's tile entities are `TileEntity.Read` → `ReadExtraData`
        // → `item.Prefix(byte)` (`MessageBuffer.cs:2454`, `TEItemFrame.cs:51`);
        // install the tr-app validator before `read_cs_save` decodes any triple.
        crate::prefix::install_te_prefix_validator();
        let blob = r.rest()?;
        let dec = DeflateDecoder::new(blob);
        // Bound the inflation (decompression bomb, AUDIT 18/a18-100): the C#
        // reads the DeflateStream incrementally and stops at the section's
        // fields (`NetMessage.cs:2355-2369`), so a hostile blob must not be
        // inflated past any genuine section body.
        let mut inner = Vec::new();
        dec.take(MAX_TILE_BLOCK_INNER as u64 + 1)
            .read_to_end(&mut inner)
            .ok()?;
        if inner.len() > MAX_TILE_BLOCK_INNER {
            log::warn!(
                "net: tile block inflates past {MAX_TILE_BLOCK_INNER} bytes; dropped"
            );
            return None;
        }
        let mut b = NetReader::new(&inner);
        let x = b.i32()?;
        let y = b.i32()?;
        let w = b.i16()?;
        let h = b.i16()?;
        // L7-8: bound the claimed tile COUNT BEFORE the `with_capacity` so a
        // corrupt/hostile `w=h=32767` cannot ask for a ~1e9-record (20+ GB)
        // allocation. The C# decode (`NetMessage.cs:2237-2240`) reads `width`
        // /`height` as bare int16 with no per-dimension bound, so guard the
        // product (one section's worth, 200x150) rather than each dimension —
        // a narrow tall/long block is still a legal wire body.
        let count = w as i64 * h as i64;
        if w < 0 || h < 0 || count > (SECTION_W as i64 * SECTION_H as i64) {
            log::warn!("net: tile block {w}x{h} exceeds a section's tile count; dropped");
            return None;
        }
        let want = count as usize;
        let mut records: Vec<TileRecord> = Vec::with_capacity(want);
        while records.len() < want {
            // The repeat count rides the same `b` byte the record decoded
            // from (`MessageBuffer.cs:2413-2418`) — returned directly instead
            // of a process-global stash (L7-13).
            let (rec, b0) = read_record(&mut b)?;
            let repeat = match (b0 & 0xC0) >> 6 {
                0 => 0usize,
                1 => b.u8()? as usize,
                _ => b.u16()? as usize,
            };
            for _ in 0..=repeat {
                records.push(rec);
                if records.len() == want {
                    break;
                }
            }
        }
        // The chest/sign/TE trailer (`MessageBuffer.cs`'s
        // `DecompressTileBlock_Inner` tail, `NetMessage.cs:2421-2455`).
        let mut chests = Vec::new();
        let chest_count = b.i16()?.max(0);
        for _ in 0..chest_count {
            chests.push(BlockChest {
                index: b.i16()?,
                x: b.i16()?,
                y: b.i16()?,
                name: b.str()?,
            });
        }
        let mut signs = Vec::new();
        let sign_count = b.i16()?.max(0);
        for _ in 0..sign_count {
            signs.push(BlockSign {
                index: b.i16()?,
                x: b.i16()?,
                y: b.i16()?,
                text: b.str()?,
            });
        }
        let te_count = b.i16()?.max(0);
        let mut tr = tr_core::binio::Reader::new(b.rest()?);
        let mut tile_entities = Vec::with_capacity(te_count as usize);
        for _ in 0..te_count {
            tile_entities.push(tr_core::tile_entities::TileEntity::read_cs_save(&mut tr)?);
        }
        Some(Self {
            x,
            y,
            w,
            h,
            records,
            chests,
            signs,
            tile_entities,
        })
    }
}

/// Reads one record back (`NetMessage.cs:2259-2418`'s field order) and
/// returns the leading `b` byte too — it carries the repeat count
/// (`MessageBuffer.cs:2413-2418`). L7-13.
fn read_record(b: &mut NetReader) -> Option<(TileRecord, u8)> {
    let b0 = b.u8()?;
    let b2 = if b0 & 0x01 != 0 { b.u8()? } else { 0 };
    let b3 = if b2 & 0x01 != 0 { b.u8()? } else { 0 };
    let b4 = if b3 & 0x01 != 0 { b.u8()? } else { 0 };
    let mut rec = TileRecord {
        active: b0 & 0x02 != 0,
        kind: 0,
        frame_important: false,
        frame_x: 0,
        frame_y: 0,
        wall: 0,
        wall_frame: 0,
        liquid: 0,
        liquid_kind: 0,
        half_brick: false,
        slope: 0,
        actuator: false,
        inactive: false,
        paint: 0,
        wall_paint: 0,
        paint_set: false,
        wall_paint_set: false,
        liquid_set: false,
        wires: 0,
        invisible_block: false,
        invisible_wall: false,
        fullbright_block: false,
        fullbright_wall: false,
    };
    if rec.active {
        rec.kind = b.u8()? as u16;
        if b0 & 0x20 != 0 {
            rec.kind |= (b.u8()? as u16) << 8;
        }
        // `MessageBuffer.cs:1397` / `NetMessage.cs:2305`: the frame pair is
        // gated by the global table, never by a flag bit (F1).
        rec.frame_important = tr_core::tileobject::frame_important(rec.kind);
        if rec.frame_important {
            rec.frame_x = b.i16()?;
            rec.frame_y = b.i16()?;
        }
    }
    if rec.active && b3 & 0x08 != 0 {
        rec.paint = b.u8()?;
    }
    if b0 & 0x04 != 0 {
        // The wall id, then — inside the SAME block — the gated colour
        // (`NetMessage.cs:2452-2458`: the colour read is gated ONLY by the
        // `b2 & 0x10` flag, never by `tile.wall != 0`). Gating on the wall
        // value dropped the colour byte for an id whose low byte is 0 (e.g.
        // wall 256) and shifted the rest of the section by one byte
        // (AUDIT a14-n15-1). There is no wall-frame byte (L7-4).
        rec.wall = b.u8()? as u16;
        if b3 & 0x10 != 0 {
            rec.wall_paint = b.u8()?;
        }
    }
    if b0 & 0x18 != 0 {
        rec.liquid = b.u8()?;
        // `NetMessage.cs:2460-2479`: the shimmer marker (`b2 & 0x80`, the
        // port's `b3`) is checked FIRST and overrides the b5 code; otherwise
        // b5 1/2/3 map to water/lava/honey (0/1/2). Adding 3 to the b5
        // value could yield 4/5 (AUDIT 18/a18-282).
        rec.liquid_kind = if b3 & 0x80 != 0 {
            3
        } else {
            ((b0 & 0x18) >> 3) - 1
        };
    }
    if b3 & 0x40 != 0 {
        rec.wall |= (b.u8()? as u16) << 8;
    }
    if b2 & 0x02 != 0 {
        rec.wires |= 1;
    }
    if b2 & 0x04 != 0 {
        rec.wires |= 2;
    }
    if b2 & 0x08 != 0 {
        rec.wires |= 4;
    }
    let shape = (b2 & 0x70) >> 4;
    // `NetMessage.cs:2495-2505`: the shape only applies when the kind is
    // solid (`Main.tileSolid[type]`) or slope-saving
    // (`TileID.Sets.NonSolidSaveSlopes[type]`) — the writer emits the bits
    // unconditionally, so a non-solid kind's shape is dropped here
    // (AUDIT a14-n15-2).
    let shape_applies = tr_core::tiledata::TILE_SOLID.has(rec.kind)
        || tr_core::tiledata::SET_NON_SOLID_SAVE_SLOPES.has(rec.kind);
    if shape != 0 && shape_applies {
        // `NetMessage.cs:2362-2373`: code 1 is half-brick, 2..5 are slopes
        // 1..4 (`(slope + 1) << 4` on the writer side).
        if shape == 1 {
            rec.half_brick = true;
        } else {
            rec.slope = shape - 1;
        }
    }
    // `wire4` is the THIRD flag byte's bit 5 (`NetMessage.cs:2385`'s
    // `b2 & 0x20`, the nested byte this module names `b3`) — the writer's
    // `flags_b3` already puts it there. Bit 5 of `b2` is part of the slope
    // code above, never a wire.
    if b3 & 0x20 != 0 {
        rec.wires |= 8;
    }
    if b3 & 0x02 != 0 {
        rec.actuator = true;
    }
    if b3 & 0x04 != 0 {
        rec.inactive = true;
    }
    if b4 & 0x02 != 0 {
        rec.invisible_block = true;
    }
    if b4 & 0x04 != 0 {
        rec.invisible_wall = true;
    }
    if b4 & 0x08 != 0 {
        rec.fullbright_block = true;
    }
    if b4 & 0x10 != 0 {
        rec.fullbright_wall = true;
    }
    Some((rec, b0))
}

/// `SendTileSquare`'s send-side rectangle clamp (`NetMessage.cs:545-572`,
/// L7-12): clamp the origin into `[w, maxTiles + w)` and its mirror on y,
/// keeping the size. Returns `(x, y, w, h)` as the wire fields.
pub fn clamp_tile_square(
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    max_tiles_x: i32,
    max_tiles_y: i32,
) -> (i16, i16, u8, u8) {
    let w = w.max(0);
    let h = h.max(0);
    let mut x = x;
    let mut y = y;
    if x < w {
        x = w;
    }
    if x >= max_tiles_x + w {
        x = max_tiles_x - w - 1;
    }
    if y < h {
        y = h;
    }
    if y >= max_tiles_y + h {
        y = max_tiles_y - h - 1;
    }
    (x as i16, y as i16, w as u8, h as u8)
}

/// A rectangle of tile changes — `SendTileSquare`'s body
/// (`NetMessage.cs:543-644`): uncompressed, three flag bytes per tile.
#[derive(Clone, Debug, PartialEq)]
pub struct SectionRange {
    pub x: i16,
    pub y: i16,
    pub w: u8,
    pub h: u8,
    /// `TileChangeType` byte (MessageBuffer.cs:1398-1402: an undefined value
    /// reads as `None`); applied by `apply_section_range`, senders still ride 0.
    pub change_type: u8,
    /// Exactly `w * h` records, **x-major**: the C# writes and reads the
    /// block with x in the OUTER loop and y inner (`NetMessage.cs:584-587`,
    /// reader `MessageBuffer.cs:1411-1413`), so `records[i]` is
    /// `(x + i / h, y + i % h)`. The port's producers
    /// (`net_apply.rs::tile_square`, the `netglue` inline builders) and the
    /// consumer (`netglue.rs::apply_section_range`) use the same order
    /// (AUDIT a14-n16-1).
    pub records: Vec<TileRecord>,
}

impl SectionRange {
    /// Builds the wire frame `[u16 len][u8 20][header][per-tile bodies]`.
    pub fn frame(&self) -> Vec<u8> {
        let mut w = NetWriter::open(id::SECTION_RANGE)
            .i16(self.x)
            .i16(self.y)
            .u8(self.w)
            .u8(self.h)
            .u8(self.change_type);
        for r in &self.records {
            let mut f1 = 0u8;
            if r.active {
                f1 |= 0x01;
            }
            if r.wall != 0 {
                f1 |= 0x04;
            }
            // `NetMessage.cs:589` gates the liquid flag on `Main.netMode ==
            // 2` (a client's square is dry); every `20` the port builds comes
            // from the host's `SendTileSquare`, so the host arm is the only
            // one that can run (L7-12).
            if r.liquid != 0 {
                f1 |= 0x08;
            }
            if r.wires & 1 != 0 {
                f1 |= 0x10;
            }
            if r.half_brick {
                f1 |= 0x20;
            }
            if r.actuator {
                f1 |= 0x40;
            }
            if r.inactive {
                f1 |= 0x80;
            }
            let mut f2 = 0u8;
            if r.wires & 2 != 0 {
                f2 |= 0x01;
            }
            if r.wires & 4 != 0 {
                f2 |= 0x02;
            }
            if r.active && r.paint != 0 {
                f2 |= 0x04;
            }
            if r.wall != 0 && r.wall_paint != 0 {
                f2 |= 0x08;
            }
            f2 |= (r.slope & 0x07) << 4;
            if r.wires & 8 != 0 {
                f2 |= 0x80;
            }
            let mut f3 = 0u8;
            if r.fullbright_block {
                f3 |= 0x01;
            }
            if r.fullbright_wall {
                f3 |= 0x02;
            }
            if r.invisible_block {
                f3 |= 0x04;
            }
            if r.invisible_wall {
                f3 |= 0x08;
            }
            w = w
                .bitsbyte(BitsByte(f1))
                .bitsbyte(BitsByte(f2))
                .bitsbyte(BitsByte(f3));
            if f2 & 0x04 != 0 {
                w = w.u8(r.paint);
            }
            if f2 & 0x08 != 0 {
                w = w.u8(r.wall_paint);
            }
            if r.active {
                w = w.u16(r.kind);
                // `NetMessage.cs:627`: the frame pair keys on the global
                // `Main.tileFrameImportant[]` table, never a wire bit (F1).
                if tr_core::tileobject::frame_important(r.kind) {
                    w = w.i16(r.frame_x).i16(r.frame_y);
                }
            }
            if r.wall != 0 {
                w = w.u16(r.wall);
            }
            if r.liquid != 0 {
                w = w.u8(r.liquid).u8(r.liquid_kind);
            }
        }
        w.finish()
    }

    /// Parses a `20` body.
    pub fn decode_from(r: &mut NetReader) -> Option<Self> {
        let x = r.i16()?;
        let y = r.i16()?;
        let w = r.u8()?;
        let h = r.u8()?;
        let change_type = r.u8()?;
        let want = (w as usize) * (h as usize);
        let mut records = Vec::with_capacity(want);
        for _ in 0..want {
            let f1 = r.bitsbyte()?.0;
            let f2 = r.bitsbyte()?.0;
            let f3 = r.bitsbyte()?.0;
            let mut rec = TileRecord {
                active: f1 & 0x01 != 0,
                kind: 0,
                frame_important: false,
                frame_x: 0,
                frame_y: 0,
                wall: 0,
                wall_frame: 0,
                liquid: 0,
                liquid_kind: 0,
                half_brick: f1 & 0x20 != 0,
                // `MessageBuffer.cs:1393-1421`: the shape code is applied only
                // inside `if (tile4.active())` (the writer emits the bits
                // unconditionally, `NetMessage.cs:607`), so an inactive cell
                // decodes slope 0.
                slope: if f1 & 0x01 != 0 { (f2 & 0x70) >> 4 } else { 0 },
                actuator: f1 & 0x40 != 0,
                inactive: f1 & 0x80 != 0,
                paint: 0,
                wall_paint: 0,
                // Presence bits: the C# assigns the byte on the wire bit,
                // even when it is zero (`MessageBuffer.cs:1437-1444`,
                // `:1483-1487`).
                paint_set: f2 & 0x04 != 0,
                wall_paint_set: f2 & 0x08 != 0,
                liquid_set: f1 & 0x08 != 0,
                wires: 0,
                invisible_block: f3 & 0x04 != 0,
                invisible_wall: f3 & 0x08 != 0,
                fullbright_block: f3 & 0x01 != 0,
                fullbright_wall: f3 & 0x02 != 0,
            };
            if f2 & 0x04 != 0 {
                rec.paint = r.u8()?;
            }
            if f2 & 0x08 != 0 {
                rec.wall_paint = r.u8()?;
            }
            if rec.active {
                rec.kind = r.u16()?;
                // `MessageBuffer.cs:1397`: the pair keys on the global table.
                rec.frame_important = tr_core::tileobject::frame_important(rec.kind);
                if rec.frame_important {
                    rec.frame_x = r.i16()?;
                    rec.frame_y = r.i16()?;
                }
            }
            if f1 & 0x04 != 0 {
                rec.wall = r.u16()?;
            }
            if f1 & 0x08 != 0 {
                rec.liquid = r.u8()?;
                rec.liquid_kind = r.u8()?;
            }
            // `MessageBuffer.cs:1379-1384` / `:1422`: `wire` = b1[4],
            // `wire2` = b2[0], `wire3` = b2[1], `wire4` = b2[7]. The port's
            // wire bits are the colour ids (red 1, blue 2, green 4, yellow 8).
            if f1 & 0x10 != 0 {
                rec.wires |= 1;
            }
            if f2 & 0x01 != 0 {
                rec.wires |= 2;
            }
            if f2 & 0x02 != 0 {
                rec.wires |= 4;
            }
            if f2 & 0x80 != 0 {
                rec.wires |= 8;
            }
            records.push(rec);
        }
        Some(Self {
            x,
            y,
            w,
            h,
            change_type,
            records,
        })
    }
}

// ---------------------------------------------------------------------------
// msg 27 / 29 — the projectile spawn+update and the despawn
// ---------------------------------------------------------------------------

/// `ProjectileKey`'s packing (`DataStructures/ProjectileKey.cs:16-31`):
/// bits 0-7 the spawner (the owner), 8-17 the slot index, 18-31 the
/// generation. The port's pool slots are stable, so the key rides as the
/// same layout.
pub fn projectile_key(owner: u8, slot: usize, generation: u16) -> i32 {
    // `ProjectileKey.Pack` (`ProjectileKey.cs:31`) masks the generation to
    // 14 bits (c23684): an unmasked generation would spill into the sign bit.
    (((generation as i32) & 0x3FFF) << 18) | ((slot as i32) << 8) | owner as i32
}

/// The inverse split of [`projectile_key`].
pub fn projectile_key_parts(key: i32) -> (u8, usize, u16) {
    let owner = (key & 0xFF) as u8;
    let slot = ((key >> 8) & 0x3FF) as usize;
    let generation = ((key >> 18) & 0x3FFF) as u16;
    (owner, slot, generation)
}

/// `msg 27`'s body (`NetMessage.cs:780-841`): the key, the position/velocity,
/// the type and the flag-gated extras. Absent conditional fields read as zero.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProjectileState {
    /// The `ProjectileKey` — see [`projectile_key`].
    pub key: i32,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub kind: i16,
    /// `ai[0]` — non-None when flags1 bit 0.
    pub ai0: Option<f32>,
    /// `ai[1]` — non-None when flags1 bit 1.
    pub ai1: Option<f32>,
    /// `bannerIdToRespondTo` — flags1 bit 3.
    pub banner_id: u16,
    /// flags1 bit 4.
    pub damage: i16,
    /// flags1 bit 5.
    pub knock_back: f32,
    /// flags1 bit 6.
    pub original_damage: i16,
    /// `ai[2]` — flags2 bit 0.
    pub ai2: Option<f32>,
    /// `number5 & 1` — flags2 bit 1 (`NetMessage.cs:795`): the client must
    /// only update a projectile that is ALREADY active under this key; the
    /// reader breaks otherwise (`MessageBuffer.cs:1797-1800`).
    pub update_active_only: bool,
    /// `number5 & 2` — flags2 bit 2 (`NetMessage.cs:796`): force a NEW
    /// projectile (a default key) even when one matches
    /// (`MessageBuffer.cs:1801-1805`); the client relays it back with
    /// `number5 = 2` (`:1835-1838`).
    pub force_new: bool,
}

impl ProjectileState {
    fn flags1(&self) -> u8 {
        let mut b = 0u8;
        // `NetMessage.cs:792-794,813-816`: each ai slot rides only when its
        // value is `!= 0f`, and flags1 bit 2 is set only when the second
        // flag byte (`bitsByte31`) is non-zero — again by VALUE, not by
        // `Option::is_some` (AUDIT 18/a18-220).
        let ai0 = self.ai0.is_some_and(|v| v != 0.0);
        let ai1 = self.ai1.is_some_and(|v| v != 0.0);
        let ai2 = self.ai2.is_some_and(|v| v != 0.0);
        if ai0 {
            b |= 0x01;
        }
        if ai1 {
            b |= 0x02;
        }
        if ai2 || self.update_active_only || self.force_new {
            b |= 0x04;
        }
        if self.banner_id != 0 {
            b |= 0x08;
        }
        if self.damage != 0 {
            b |= 0x10;
        }
        if self.knock_back != 0.0 {
            b |= 0x20;
        }
        if self.original_damage != 0 {
            b |= 0x40;
        }
        b
    }

    fn write_to(&self, w: NetWriter) -> NetWriter {
        // The second flag byte (`bitsByte31`, `NetMessage.cs:790-796`): ai2
        // presence (`ai[2] != 0f`) plus the two spawn flags. Written only
        // when non-zero, and flags1 bit 2 says whether it rides (`:813-821`).
        let mut f2 = 0u8;
        if self.ai2.is_some_and(|v| v != 0.0) {
            f2 |= 0x01;
        }
        if self.update_active_only {
            f2 |= 0x02;
        }
        if self.force_new {
            f2 |= 0x04;
        }
        let mut w = w
            .i32(self.key)
            .f32(self.x)
            .f32(self.y)
            .f32(self.vx)
            .f32(self.vy)
            .i16(self.kind)
            .bitsbyte(BitsByte(self.flags1()));
        if f2 != 0 {
            w = w.bitsbyte(BitsByte(f2));
        }
        // `NetMessage.cs:822-849`: a zero ai value never rides (bit unset).
        if let Some(v) = self.ai0.filter(|&v| v != 0.0) {
            w = w.f32(v);
        }
        if let Some(v) = self.ai1.filter(|&v| v != 0.0) {
            w = w.f32(v);
        }
        if self.banner_id != 0 {
            w = w.u16(self.banner_id);
        }
        if self.damage != 0 {
            w = w.i16(self.damage);
        }
        if self.knock_back != 0.0 {
            w = w.f32(self.knock_back);
        }
        if self.original_damage != 0 {
            w = w.i16(self.original_damage);
        }
        if let Some(v) = self.ai2.filter(|&v| v != 0.0) {
            w = w.f32(v);
        }
        w
    }

    fn read_from(r: &mut NetReader) -> Option<Self> {
        let key = r.i32()?;
        let x = r.f32()?;
        let y = r.f32()?;
        let vx = r.f32()?;
        let vy = r.f32()?;
        let kind = r.i16()?;
        let f1 = r.bitsbyte()?.0;
        let f2 = if f1 & 0x04 != 0 { r.bitsbyte()?.0 } else { 0 };
        Some(Self {
            key,
            x,
            y,
            vx,
            vy,
            kind,
            ai0: if f1 & 0x01 != 0 { Some(r.f32()?) } else { None },
            ai1: if f1 & 0x02 != 0 { Some(r.f32()?) } else { None },
            banner_id: if f1 & 0x08 != 0 { r.u16()? } else { 0 },
            damage: if f1 & 0x10 != 0 { r.i16()? } else { 0 },
            knock_back: if f1 & 0x20 != 0 { r.f32()? } else { 0.0 },
            original_damage: if f1 & 0x40 != 0 { r.i16()? } else { 0 },
            ai2: if f2 & 0x01 != 0 { Some(r.f32()?) } else { None },
            update_active_only: f2 & 0x02 != 0,
            force_new: f2 & 0x04 != 0,
        })
    }

    /// Builds the frame `[u16 len][u8 27][body]`.
    pub fn frame(&self) -> Vec<u8> {
        self.write_to(NetWriter::open(id::PROJECTILE)).finish()
    }
}

/// `msg 28`'s body (`NetMessage.cs:844-850`): the NPC slot, the generation,
/// the damage, the knockback, the hit direction (offset by one on the wire)
/// and the crit flag.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NpcStrike {
    /// The NPC's slot index.
    pub npc: u8,
    /// The generation the sender struck — the host drops a mismatch
    /// (`MessageBuffer.cs:1856-1859`).
    pub generation: u8,
    pub damage: i16,
    pub knock_back: f32,
    /// The wire byte minus 1 as a full-width int (`-1..=254`, not an `i8`
    /// wrap: wire byte 200 is `199`, `MessageBuffer.cs:1851`) — mirrors
    /// PlayerHurtV2/PlayerDeathV2. `0xFF` wraps to 0 for the -1 sentinel
    /// (`NetMessage.cs:857`).
    pub hit_direction: i16,
    /// `MessageBuffer.cs:1872`: `b15 == 1` — any other byte is non-crit.
    pub crit: bool,
}

impl NpcStrike {
    fn write_to(&self, w: NetWriter) -> NetWriter {
        w.u8(self.npc)
            .u8(self.generation)
            .i16(self.damage)
            .f32(self.knock_back)
            .u8(self.hit_direction.wrapping_add(1) as u8)
            .bool(self.crit)
    }

    fn read_from(r: &mut NetReader) -> Option<Self> {
        let npc = r.u8()?;
        let generation = r.u8()?;
        let damage = r.i16()?;
        let knock_back = r.f32()?;
        let hit_direction = (r.u8()? as i16) - 1;
        // `MessageBuffer.cs:1852,1872`: the crit flag is `b15 == 1`, not a
        // non-zero truthiness test (AUDIT 18/a18-214).
        let crit = r.u8()? == 1;
        Some(Self {
            npc,
            generation,
            damage,
            knock_back,
            hit_direction,
            crit,
        })
    }
}

// ===========================================================================
// Transport — the game-thread-facing queues
// ===========================================================================

/// Upper bound on the server's decoded-event queue (in events). The C#
/// server only issues another `AsyncReceive` while its per-client
/// 131070-byte read buffer has room (`MessageBuffer.cs:32-38`) — the
/// `ReadBufferFull` gate (`RemoteClient.cs:67,301-304`). The fixed receive
/// window back-pressures the peer instead of buffering without limit; the
/// port's reader blocks on this bounded channel once the game loop falls
/// behind, so the TCP window closes instead (AUDIT 18/a18-102).
const EVENT_QUEUE_CAPACITY: usize = 256;

/// Events the host's game loop consumes: raw messages, to be gated and
/// dispatched by `netglue`'s state tables (the `GetData` logic — the reader
/// threads stay I/O-only so the states are never read/written concurrently).
#[derive(Debug)]
pub enum ServerEvent {
    /// One decoded message from the peer in slot `id`.
    Frame { id: u32, msg: C2s },
    // AUDIT a14-n17-10: no `BadFrame` variant — an undecodable frame is
    // skipped in the reader (the C# `GetData` drop, `MessageBuffer.cs:140-143`),
    // never surfaced as an event, so the old variant was unreachable.
    /// The peer went away (reader EOF or a kick).
    Closed { id: u32 },
    /// A connection was accepted and its slot registered; the host answers
    /// with `163 ServerInfo` right away, before any inbound frame
    /// (`Netplay.cs:254-256` `ProcessPendingConnections`: `Clients[num].Reset();
    /// Clients[num].Activate(result); NetMessage.SendData(163, num);`).
    Accepted { id: u32 },
}

/// Events a joining client's game loop consumes.
#[derive(Debug)]
pub enum ClientEvent {
    Frame(S2c),
    // AUDIT a14-n17-10: unreachable `BadFrame` removed (same skip policy).
    /// The peer went away (reader EOF, kick) **or** the established client
    /// socket failed. A refused/timed-out connect attempt is retried
    /// (`Netplay.cs:644-676`), so it does not surface here until cancelled.
    Closed,
}

/// The `NetworkText` on the wire for a `2 Disconnect` reason. C# sends kick
/// reasons as `NetworkText.FromKey` / `Lang.mp[n].ToNetworkText()` (mode 2,
/// `Localization/NetworkText.cs:57-63`, `LocalizedText.cs:136-139`,
/// `Netplay.cs:261`, `:277-278`); a literal (mode 0) is kept for local
/// round-trip tests and decompiled text frames.
#[derive(Clone, Debug, PartialEq)]
pub enum DisconnectReason {
    /// `NetworkText.FromLiteral`: mode 0 + the text.
    Literal(String),
    /// `NetworkText.FromKey(key, subs)`: mode 2 + key + count + literal subs.
    Key { key: String, subs: Vec<String> },
}

impl DisconnectReason {
    /// `NetworkText.FromKey(key)` with no substitutions.
    pub fn key(key: &str) -> Self {
        Self::Key {
            key: key.to_string(),
            subs: Vec::new(),
        }
    }

    /// The reason text shown locally (`NetworkText.ToString`,
    /// `NetworkText.cs:132-177`): a keyed reason resolves through
    /// `Language.GetTextValue` with its substitutions.
    pub fn text(&self) -> String {
        self.text_with(false)
    }

    /// [`Self::text`] with the local `Main.HidePassword` setting
    /// (`Settings::hide_password`): a `Crossplay.UPNPMessage` reason masks its
    /// literal substitutions with one `*` per UTF-16 code unit
    /// (`NetworkText.cs:146-165`, c6950).
    pub fn text_with(&self, hide_password: bool) -> String {
        match self {
            Self::Literal(s) => s.clone(),
            Self::Key { key, subs } => {
                if hide_password && key == "Crossplay.UPNPMessage" {
                    let masked: Vec<String> = subs
                        .iter()
                        .map(|s| "*".repeat(s.encode_utf16().count()))
                        .collect();
                    crate::lang::text_args(key, &masked)
                } else {
                    crate::lang::text_args(key, subs)
                }
            }
        }
    }

    /// `NetworkText.IsFromKey` (`NetworkText.cs:123-130`): the auto-password
    /// gate checks `IsFromKey("LegacyMultiplayer.1")` on a kick reason.
    pub fn is_from_key(&self, key: &str) -> bool {
        matches!(self, Self::Key { key: k, .. } if k == key)
    }
}

impl From<String> for DisconnectReason {
    fn from(s: String) -> Self {
        Self::Literal(s)
    }
}

impl From<&str> for DisconnectReason {
    fn from(s: &str) -> Self {
        Self::Literal(s.to_string())
    }
}

/// `NetworkText.Serialize` for `Mode.LocalizationKey`
/// (`Localization/NetworkText.cs:65-82`): the mode byte 2, the key, the
/// substitution-count byte, then each substitution as a literal `NetworkText`
/// (mode 0 + text).
fn write_keyed_text(w: NetWriter, key: &str, subs: &[String]) -> NetWriter {
    let mut w = w.u8(2).str(key).u8(subs.len() as u8);
    for s in subs {
        w = w.u8(0).str(s);
    }
    w
}

/// One peer's outbound queue: frames plus a "close after this one" flag so a
/// kick's `Disconnect` is flushed before the socket shuts down (`Netplay.cs`
/// `KickClient`'s pre-written full buffer, `:193-215`), plus a `closed` flag
/// that releases the socket with no packet at all (`Outbox::close`).
struct Outbox {
    queue: Mutex<OutboxState>,
    cv: Condvar,
    /// A cloned socket handle for a cross-thread `shutdown(Both)` so a writer
    /// parked in `write_all` (or a reader parked in `read_exact`) returns when
    /// the peer is hard-closed ([`Outbox::hard_close`], the C# `Socket.Close()`
    /// at `Netplay.cs:798-805` / `RemoteClient.cs:255-264`). Attached once the
    /// connection is established via [`Outbox::attach_socket`].
    sock: Mutex<Option<TcpStream>>,
}

/// One peer's outbox state under a single lock: the frame queue plus the
/// `closed` flag. Keeping both under the same mutex closes the lost-wakeup
/// window between `pop`'s empty check and its `Condvar::wait` (AUDIT
/// 18/a18-014).
struct OutboxState {
    frames: VecDeque<(Vec<u8>, bool)>,
    /// Set by [`Outbox::close`] / [`Outbox::hard_close`]; the writer shuts the
    /// socket down as soon as the queue drains (AUDIT a14-n18-1).
    closed: bool,
}

impl Outbox {
    fn new() -> Self {
        Self {
            queue: Mutex::new(OutboxState {
                frames: VecDeque::new(),
                closed: false,
            }),
            cv: Condvar::new(),
            sock: Mutex::new(None),
        }
    }
    fn push(&self, frame: Vec<u8>, close: bool) {
        if let Ok(mut q) = self.queue.lock() {
            q.frames.push_back((frame, close));
        }
        self.cv.notify_one();
    }
    fn pop(&self) -> Option<(Vec<u8>, bool)> {
        let mut q = self.queue.lock().expect("net outbox lock");
        loop {
            if let Some(f) = q.frames.pop_front() {
                return Some(f);
            }
            if q.closed {
                return None;
            }
            q = self.cv.wait(q).expect("net outbox lock");
        }
    }
    /// Whether [`Outbox::close`] has been called (the peer was cancelled or
    /// dropped). The client connector checks it once the TCP connect returns
    /// so a cancelled join does not spawn reader/writer threads.
    fn is_closed(&self) -> bool {
        self.queue.lock().map(|q| q.closed).unwrap_or(true)
    }
    /// Releases the peer **without** a packet: the blocked writer wakes, shuts
    /// the socket down and exits — the C# `Socket.Close()`
    /// (`Netplay.cs:798-805`, `RemoteClient.cs:255-264`). AUDIT a14-n18-1: a
    /// peer-initiated close used to leave the writer thread and its fd alive
    /// forever. AUDIT 18/a18-014: the flag is set under the queue's own mutex
    /// and `notify_all` follows, so a `pop` between its empty check and
    /// `Condvar::wait` cannot miss the wakeup.
    fn close(&self) {
        let mut q = self.queue.lock().expect("net outbox lock");
        q.closed = true;
        drop(q);
        self.cv.notify_all();
    }
}

/// A server-side client slot: the connection's state (the C#
/// `Netplay.Clients[i].State`), the name the peer announced and the idle
/// stamp that drives `TimeOutTimer` (`MessageBuffer.cs:127-134`).
#[derive(Clone, Debug)]
pub struct Slot {
    pub state: i32,
    pub name: String,
    pub last_seen: Instant,
    /// `Main.player[id].inventory` — the peer's slot state, fed by the
    /// `5 PlayerInventory` messages (`MessageBuffer.cs:399-462`). The C#'s
    /// server keeps the same per-client copy of the inventory. The key is
    /// the vanilla `PlayerItemSlotID.SlotId` (i16 — bank4 rides 699+;
    /// `MessageBuffer.cs:402` reads `ReadInt16`, W4-c28).
    pub inventory: HashMap<i16, NetItem>,
    /// `RemoteClient.TileSections` (`RemoteClient.cs:35`): the flattened
    /// `sections_w * sections_h` latch grid of the sections already streamed.
    pub sections: Vec<bool>,
    /// The grid width the latch is sized for (0 = not allocated yet).
    pub sections_w: i32,
    /// `Main.player[id].unlockedBiomeTorches` — the server's copy, fed by
    /// `4 PlayerInfo`'s bitsByte25 bit 2 (`MessageBuffer.cs:370`, W4-f33).
    pub unlocked_biome_torches: bool,
    /// `Main.player[id].UsingBiomeTorches` — bitsByte25 bit 0
    /// (`MessageBuffer.cs:368`, W4-f33).
    pub using_biome_torches: bool,
    /// `Main.player[id].happyFunTorchTime` — bitsByte25 bit 1
    /// (`MessageBuffer.cs:369`, W4-f33).
    pub happy_fun_torch_time: bool,
    /// The peer's remote IP (`Netplay.Clients[id].Socket.GetRemoteAddress()`,
    /// the `DoesPlayerSlotCountAsAHost` input at `Netplay.cs:432-439`). `None`
    /// until the accept records it. W4-g51 FINAL id-139.
    pub peer_ip: Option<std::net::IpAddr>,
    /// `NetMessage.buffer[id].broadcast` (`MessageBuffer.cs:35`/`:81`, set
    /// `:980` when the slot reaches State 10): the `SendData` fan-out gate —
    /// only the default arm's `10 TileBlock` bypasses it for State >= 3
    /// (`NetMessage.cs:1910`).
    pub broadcast: bool,
    /// `RemoteClient.TileSectionsCheckTime` (`RemoteClient.cs:37`): the last
    /// `Main.GameUpdateCount` each section was checked at — `IsSectionActive`
    /// (`:231-235`) reads it with the 60-tick `SectionInactiveTime` window
    /// (`DataStructures/ActiveSections.cs:65`), NOT the streamed latch above.
    pub section_check_time: Vec<u32>,
    /// `Main.player[id].ateArtisanBread` — the server's copy, fed by
    /// `4 PlayerInfo`'s bitsByte26 bit 6 (`MessageBuffer.cs:380`, W4-g90).
    pub ate_artisan_bread: bool,
    /// The seven `bitsByte26` unlock bits — the server's copies, fed by
    /// `MessageBuffer.cs:374-380` (W4-g90 lane 7): bits 0..=6 in wire order
    /// `(crystal, fruit, arcane, pearl, gummy, ambrosia, artisan bread)`.
    pub shimmer_unlocks: [bool; 7],
    /// `Main.player[id].difficulty` — the server's copy, fed by `4 PlayerInfo`
    /// bitsByte24 bits 0/1/3 (`MessageBuffer.cs:348-361`, c2659/c2661).
    pub difficulty: i32,
    /// `Main.player[id].extraAccessory` — bitsByte24 bit 2
    /// (`MessageBuffer.cs:366`, c2660/c2661).
    pub extra_accessory: bool,
    /// `Main.player[id].unlockedSuperCart` / `.enabledSuperCart` —
    /// bitsByte25 bits 3/4 (`MessageBuffer.cs:371-372`, c2660/c2661).
    pub unlocked_super_cart: bool,
    pub enabled_super_cart: bool,
    /// Whether `163 ServerInfo` has already been queued for this slot (the
    /// accept event sends it immediately, `Netplay.cs:254-256`; the first
    /// `1 Connect` arm is only a fallback when this is still false).
    pub server_info_sent: bool,
}

type Slots = Arc<Mutex<HashMap<u32, Slot>>>;
type Clients = Arc<Mutex<HashMap<u32, Arc<Outbox>>>>;

/// Expected to be held in the lock order `slots` -> `clients` (the accept
/// registration, the reader teardown and `sweep_timeouts` all follow it).
/// Removes `id`'s slot for a peer whose reader has exited. Only the reader
/// that still owns the `clients` entry (`Arc::ptr_eq`) may tear the slot
/// down: a timed-out slot is already out of `slots` while its outbox is still
/// in `clients`, and once both are clear the accept loop may reuse the id —
/// an old reader must not delete the new peer's slot or emit a stale `Closed`
/// (AUDIT 18/a18-083).
///
/// Returns `None` when this outbox is no longer the `clients` entry for `id`
/// (a stale reader); otherwise `Some(had_slot)` where `had_slot == false`
/// means a timeout sweep already removed the slot and reported the id.
///
/// The `clients` entry is kept as a tombstone until the host consumes the
/// peer's `Closed` event and calls [`Server::ack_closed`] — the id is never
/// reused while earlier `Frame` events from the old connection may still sit
/// ahead of `Closed` in the event channel (the C# reuses a slot synchronously
/// on the main thread, `Netplay.cs:254-256`, `NetMessage.cs:2661-2684`).
fn release_client(
    slots: &Slots,
    clients: &Clients,
    id: u32,
    out_reader: &Arc<Outbox>,
) -> Option<bool> {
    let mut s = slots.lock().expect("net slots lock");
    let c = clients.lock().expect("net clients lock");
    if !c.get(&id).is_some_and(|o| Arc::ptr_eq(o, out_reader)) {
        return None;
    }
    Some(s.remove(&id).is_some())
}

/// Drops the `clients` tombstone left by [`release_client`] once the host has
/// consumed the peer's `Closed` event (no earlier `Frame` for that connection
/// can still be queued, so the id is safe to reuse).
fn finish_release(clients: &Clients, id: u32) {
    let mut c = clients.lock().expect("net clients lock");
    c.remove(&id);
}

/// Host side: the listener, the per-peer slots and the senders map.
pub struct Server {
    pub events: Receiver<ServerEvent>,
    slots: Slots,
    clients: Clients,
    addr: String,
    password: String,
    /// `Main.motd` (`Main.cs:1959`, default ""): sent verbatim by
    /// `greetPlayer` when non-empty (`NetMessage.cs:2908-2915`).
    motd: String,
    /// A second handle on the listening socket so [`Drop`] can release the
    /// port (`Netplay.cs:308-353`'s listener) — AUDIT a14-n17-12.
    listener: Arc<TcpListener>,
    /// The accept loop's stop flag ([`Server::stop`]).
    stop: Arc<AtomicBool>,
}

impl Server {
    /// Binds `0.0.0.0:port` so LAN and internet clients can reach the host
    /// (`Netplay.cs`'s `TcpListener`). `port = 0` picks an ephemeral port —
    /// read it back with [`Server::addr`] (tests do exactly that).
    /// The password gates the join (`Netplay.ServerPassword`); an empty one
    /// skips `37 PasswordRequest` (`MessageBuffer.cs:208-214`).
    pub fn start(port: u16, password: String) -> std::io::Result<Server> {
        let listener = TcpListener::bind(("0.0.0.0", port))?;
        let bound = listener.local_addr()?;
        // A wildcard bind reports `0.0.0.0`, which no client can dial
        // (WSAEADDRNOTAVAIL); report the loopback dial-back instead. The UI
        // shows the LAN addresses separately.
        let addr = if bound.ip().is_unspecified() {
            format!("127.0.0.1:{}", bound.port())
        } else {
            bound.to_string()
        };
        let (tx, rx) = mpsc::sync_channel::<ServerEvent>(EVENT_QUEUE_CAPACITY);
        let clients: Clients = Arc::new(Mutex::new(HashMap::new()));
        let slots: Slots = Arc::new(Mutex::new(HashMap::new()));
        let clients_accept = clients.clone();
        let slots_accept = slots.clone();
        let listener = Arc::new(listener);
        let listener_accept = listener.clone();
        let stop = Arc::new(AtomicBool::new(false));
        let stop_accept = stop.clone();
        thread::spawn(move || {
            const FIRST_CLIENT_ID: u32 = 1;
            // `Main.maxNetPlayers = 255` (`Main.cs:1114`) and the ids are
            // byte-sized on the wire. The port reserves id 0 for the host and
            // 255 for the "no player" sentinel, so a client id must stay in
            // 1..=254 (L7-14). Reuse the lowest free slot like
            // `Netplay.FindNextOpenClientSlot` (`Netplay.cs:852-862`) instead
            // of a monotonic counter that would exhaust the byte range after
            // a few hundred cumulative joins.
            const LAST_CLIENT_ID: u32 = MAX_CONNECTIONS as u32 - 2;
            loop {
                let (stream, _) = match listener_accept.accept() {
                    Ok(s) => s,
                    Err(e) => {
                        if stop_accept.load(Ordering::SeqCst) {
                            break;
                        }
                        // `TcpSocket.ListenLoop` (`TcpSocket.cs:203-217`):
                        // the C# wraps `AcceptTcpClient` in try/catch and keeps
                        // looping while `_isListening && !Netplay.Disconnect`.
                        // A transient accept error must not kill the listener
                        // for the rest of the session (AUDIT 18/a18-101).
                        log::warn!("net: accept failed ({e}); listener continues");
                        thread::sleep(Duration::from_millis(10));
                        continue;
                    }
                };
                if stop_accept.load(Ordering::SeqCst) {
                    // The throw-away connection `Server::stop` dials to wake
                    // this blocking accept: drop it and leave the loop so the
                    // listener (and the port) can be released.
                    let _ = stream.shutdown(std::net::Shutdown::Both);
                    break;
                }
                let _ = stream.set_nodelay(true);
                // The peer's remote IP — `DoesPlayerSlotCountAsAHost`'s
                // `IsLocalHost` input (`Netplay.cs:432-439`, W4-g51 id-139).
                let peer_ip = stream.peer_addr().ok().map(|a| a.ip());
                let outbox = Arc::new(Outbox::new());
                // The hard-close shutdown handle (`Outbox::hard_close`) — the
                // timeout sweep and `Client::drop` shut the socket down from
                // another thread to unblock a writer stuck in `write_frame`.
                outbox.attach_socket(&stream);
                // The accept-time server-full kick (`Netplay.cs:246-263`,
                // `KickClient` `:266-288`) - pre-writing the disconnect
                // before the slot exists. The reason is the
                // `NetworkText.FromKey("CLI.ServerIsFull")` key (`Netplay.cs:261`,
                // c7071).
                //
                // An id is free only when BOTH maps are clear: the sweep
                // removes the slot before the peer's reader has dropped
                // its outbox, and re-using such an id would let the old
                // reader delete the new peer's queue (AUDIT a14-n17-3).
                // Allocate and register while holding both locks (in the
                // slots -> clients order) so the reader teardown and the
                // id check see each other atomically (AUDIT 18/a18-083).
                let id = {
                    let mut slots_guard = slots_accept.lock().expect("net slots lock");
                    let mut clients_guard = clients_accept.lock().expect("net clients lock");
                    let free = (FIRST_CLIENT_ID..=LAST_CLIENT_ID).find(|id| {
                        !slots_guard.contains_key(id) && !clients_guard.contains_key(id)
                    });
                    if let Some(id) = free {
                        clients_guard.insert(id, outbox.clone());
                        slots_guard.insert(
                            id,
                            Slot {
                                state: slot_state::FRESH,
                                name: String::new(),
                                last_seen: Instant::now(),
                                inventory: HashMap::new(),
                                sections: Vec::new(),
                                sections_w: 0,
                                unlocked_biome_torches: false,
                                using_biome_torches: false,
                                happy_fun_torch_time: false,
                                peer_ip,
                                broadcast: false,
                                section_check_time: Vec::new(),
                                ate_artisan_bread: false,
                                shimmer_unlocks: [false; 7],
                                difficulty: 0,
                                extra_accessory: false,
                                unlocked_super_cart: false,
                                enabled_super_cart: false,
                                server_info_sent: false,
                            },
                        );
                    }
                    free
                };
                let Some(id) = id else {
                    // `Netplay.cs:261`: `KickClient(result,
                    // NetworkText.FromKey("CLI.ServerIsFull"))` — mode 2, not
                    // the host-localized literal (c7071).
                    let frame = S2c::Disconnect(DisconnectReason::key("CLI.ServerIsFull")).encode();
                    let mut w = stream;
                    let _ = write_frame(&mut w, &frame);
                    let _ = w.shutdown(std::net::Shutdown::Both);
                    continue;
                };
                let Ok(mut reader) = stream.try_clone() else {
                    // Roll the half-made slot back: with the clone failed
                    // there is no reader/writer pair, and a slot with no
                    // threads is a phantom the peer's queue keeps filling
                    // (AUDIT a14-n17-11).
                    {
                        let mut s = slots_accept.lock().expect("net slots lock");
                        let mut c = clients_accept.lock().expect("net clients lock");
                        c.remove(&id);
                        s.remove(&id);
                    }
                    let mut w = stream;
                    let _ = w.shutdown(std::net::Shutdown::Both);
                    continue;
                };
                let mut writer = stream;
                let out = outbox.clone();
                thread::spawn(move || loop {
                    let Some((frame, close)) = out.pop() else {
                        // The outbox was closed with no packet pending: shut
                        // the socket so the reader clone wakes too.
                        let _ = writer.shutdown(std::net::Shutdown::Both);
                        break;
                    };
                    if write_frame(&mut writer, &frame).is_err() {
                        // The peer's socket failed: release the reader
                        // clone too and close the outbox — the C#
                        // `SendCallback` catch calls `CloseConnection()`
                        // (`TcpSocket.cs:123-131`, AUDIT 18/a18-103).
                        out.close();
                        let _ = writer.shutdown(std::net::Shutdown::Both);
                        break;
                    }
                    if close {
                        out.close();
                        let _ = writer.shutdown(std::net::Shutdown::Both);
                        break;
                    }
                });
                // `Netplay.cs:254-256` `ProcessPendingConnections`: the slot
                // is activated and `SendData(163, num)` runs on accept, before
                // any client frame. Tell the host loop now, before this
                // reader can emit a `Frame`, so the host queues `163 ServerInfo`
                // ahead of the `1 Connect` answer (c7068/c7069).
                let _ = tx.send(ServerEvent::Accepted { id });
                let tx = tx.clone();
                let slots = slots_accept.clone();
                let clients = clients_accept.clone();
                let out_reader = outbox.clone();
                thread::spawn(move || {
                    loop {
                        let frame = match read_frame(&mut reader) {
                            Ok(f) => f,
                            // A sub-3 length is a corrupted prefix: the C#
                            // `CheckBytes` catch resets the buffer (`num2 = 0;
                            // num = 0`, `totalData = 0`, `NetMessage.cs:2688-
                            // 2701`) and keeps the socket; drop the bad header
                            // and keep reading (AUDIT 18/a18-268).
                            Err(e) if e.kind() == std::io::ErrorKind::InvalidData => {
                                log::warn!(
                                    "net: slot {id} sent an invalid packet length; buffer reset ({e})"
                                );
                                continue;
                            }
                            Err(_) => break,
                        };
                        slots
                            .lock()
                            .expect("net slots lock")
                            .entry(id)
                            .and_modify(|s| s.last_seen = Instant::now());
                        let msg_id = frame[0];
                        // `MessageBuffer.cs:140-143` ignores ids past
                        // `MessageID.Count` (= 166 here) and its `CheckBytes`
                        // try/catch (`NetMessage.cs:2659`, `:2688-2693`) only
                        // logs a malformed body — it never drops the peer
                        // (L7-8). Unknown/truncated messages are logged and
                        // skipped; only the framing handles a hard error.
                        match C2s::decode(msg_id, &mut NetReader::new(&frame[1..])) {
                            Some(msg) => {
                                if tx.send(ServerEvent::Frame { id, msg }).is_err() {
                                    break;
                                }
                            }
                            None => {
                                log::warn!(
                                    "net: ignored undecodable message id {msg_id} from slot {id}"
                                );
                            }
                        }
                    }
                    // Release the socket before dropping the maps: the writer
                    // thread is parked on this outbox and would otherwise
                    // hold the only live fd forever (AUDIT a14-n18-1).
                    // Hard-close: `shutdown(Both)` also aborts a writer stuck
                    // in a blocking `write_all` on a non-reading peer.
                    out_reader.hard_close();
                    // Removes `slots` first; the `clients` tombstone stays
                    // until the host consumes the `Closed` event and acks it
                    // (`Server::ack_closed`), so earlier `Frame` events from
                    // this connection can never reach a new peer that reuses
                    // the id (C# `RemoteClient.Reset` runs synchronously on
                    // the main thread, `RemoteClient.cs:255-280`,
                    // `Netplay.cs:852-862`, AUDIT 18/a18-083, c7070).
                    if let Some(_had_slot) = release_client(&slots, &clients, id, &out_reader) {
                        let _ = tx.send(ServerEvent::Closed { id });
                    }
                });
            }
        });
        Ok(Server {
            events: rx,
            slots,
            clients,
            addr,
            password,
            // `Main.motd` (`Main.cs:1959`): the `TR_MOTD` launch pin stands in
            // for the C# `-motd` argument / serverconfig `motd=` row.
            motd: crate::env::server_motd().unwrap_or_default(),
            listener,
            stop,
        })
    }

    /// Asks the accept loop to stop and wakes its blocking `accept` with a
    /// throw-away connection, so the listening socket (and its port) is
    /// released when the host returns to the menu (AUDIT a14-n17-12). The
    /// listener itself is freed when the `Server` drops.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
        // The wake-up dial must reach a dialable address; the wildcard bind
        // reports `0.0.0.0`, so ask the listener for its real port and reuse
        // the advertised loopback host (this also keeps the listener handle
        // owned by the `Server`, so the port is released with the struct and
        // not with the accept thread).
        let port = self.listener.local_addr().ok().map(|a| a.port());
        let wake = match port {
            Some(p) => format!("127.0.0.1:{p}"),
            None => self.addr.clone(),
        };
        let _ = TcpStream::connect(wake);
    }

    pub fn addr(&self) -> &str {
        &self.addr
    }

    pub fn password(&self) -> &str {
        &self.password
    }

    /// `Main.motd` (`Main.cs:1959`): the configured greeting line
    /// (`NetMessage.cs:2908-2915`); empty = the vanilla default.
    pub fn motd(&self) -> &str {
        &self.motd
    }

    pub fn client_count(&self) -> usize {
        self.slots.lock().map(|s| s.len()).unwrap_or(0)
    }

    /// Releases the `clients` tombstone for `id` once the host has handled its
    /// `Closed` event (see [`release_client`]). Until this runs the accept
    /// loop cannot reuse the id, so earlier `Frame` events for the old
    /// connection can never be dispatched against a new peer (c7070).
    pub fn ack_closed(&self, id: u32) {
        finish_release(&self.clients, id);
    }

    /// Whether the accept-time `163 ServerInfo` was already queued for this
    /// slot (`Netplay.cs:254-256`).
    pub fn server_info_sent(&self, id: u32) -> bool {
        self.slots
            .lock()
            .ok()
            .and_then(|s| s.get(&id).map(|c| c.server_info_sent))
            .unwrap_or(false)
    }

    /// Records that `163 ServerInfo` was queued for this slot so the first
    /// `1 Connect` frame does not send it a second time.
    pub fn mark_server_info_sent(&self, id: u32) {
        if let Ok(mut s) = self.slots.lock() {
            if let Some(c) = s.get_mut(&id) {
                c.server_info_sent = true;
            }
        }
    }

    /// W4-g52 — whether the slot's `NetMessage.buffer[id].broadcast` gate is
    /// open (`MessageBuffer.cs:980`, State 10). The flag-motion callers
    /// (`ProjSync::note_broadcast`'s per-client legs, `NetMessage.cs:1784`)
    /// skip not-connected / not-broadcast slots before writing flags.
    pub fn broadcast_open(&self, id: u32) -> bool {
        self.slots
            .lock()
            .ok()
            .and_then(|s| s.get(&id).map(|c| c.broadcast))
            .unwrap_or(false)
    }

    pub fn state(&self, id: u32) -> i32 {
        self.slots
            .lock()
            .ok()
            .and_then(|s| s.get(&id).map(|c| c.state))
            .unwrap_or(slot_state::FRESH)
    }

    pub fn set_state(&self, id: u32, state: i32) {
        if let Ok(mut s) = self.slots.lock() {
            if let Some(c) = s.get_mut(&id) {
                c.state = state;
                // `NetMessage.buffer[whoAmI].broadcast = true`
                // (`MessageBuffer.cs:980`): the `12 PlayerSpawn` arm raises
                // State 3 -> 10 and opens the slot's `SendData` fan-out gate
                // in the same step. The flag never lowers again (the slot
                // dies instead — `Reset` `:81` clears it on reuse).
                if state >= slot_state::IN_WORLD {
                    c.broadcast = true;
                }
            }
        }
    }

    pub fn slot_name(&self, id: u32) -> String {
        self.slots
            .lock()
            .ok()
            .and_then(|s| s.get(&id).map(|c| c.name.clone()))
            .unwrap_or_default()
    }

    pub fn set_slot_name(&self, id: u32, name: String) {
        if let Ok(mut s) = self.slots.lock() {
            if let Some(c) = s.get_mut(&id) {
                c.name = name;
            }
        }
    }

    /// The server's `Main.player[id]` biome-torch trio write
    /// (`MessageBuffer.cs:367-372`, bitsByte25, W4-f33): `UsingBiomeTorches`
    /// (bit 0), `happyFunTorchTime` (bit 1), `unlockedBiomeTorches` (bit 2) of
    /// the `4 PlayerInfo` bitsByte21 (`NetMessage.cs:183-189`).
    pub fn set_slot_torch_flags(&self, id: u32, using: bool, happy: bool, unlocked: bool) {
        if let Ok(mut s) = self.slots.lock() {
            if let Some(c) = s.get_mut(&id) {
                c.using_biome_torches = using;
                c.happy_fun_torch_time = happy;
                c.unlocked_biome_torches = unlocked;
            }
        }
    }

    /// The server's copy of the peer's biome-torch trio (a snapshot).
    pub fn slot_torch_flags(&self, id: u32) -> (bool, bool, bool) {
        self.slots
            .lock()
            .ok()
            .and_then(|s| {
                s.get(&id)
                    .map(|c| (c.using_biome_torches, c.happy_fun_torch_time, c.unlocked_biome_torches))
            })
            .unwrap_or((false, false, false))
    }

    /// `Netplay.DoesPlayerSlotCountAsAHost` (`Netplay.cs:432-439`):
    /// `State == 10 && Socket.GetRemoteAddress().IsLocalHost()`. The C#
    /// `TcpAddress.IsLocalHost` is `Address.Equals(IPAddress.Loopback)`
    /// (`Net/TcpAddress.cs:23-26`) — exactly IPv4 127.0.0.1 (NOT the IPv6
    /// loopback, NOT the whole 127/8 block). W4-g51 FINAL id-139.
    pub fn slot_counts_as_host(&self, id: u32) -> bool {
        self.slots
            .lock()
            .ok()
            .and_then(|s| {
                s.get(&id).map(|c| {
                    c.state == slot_state::IN_WORLD
                        && c.peer_ip
                            == Some(std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST))
                })
            })
            .unwrap_or(false)
    }

    /// The server's `Main.player[id].ateArtisanBread` write
    /// (`MessageBuffer.cs:380`, W4-g90).
    pub fn set_slot_artisan_bread(&self, id: u32, v: bool) {
        if let Ok(mut s) = self.slots.lock() {
            if let Some(c) = s.get_mut(&id) {
                c.ate_artisan_bread = v;
            }
        }
    }

    /// The server's `Main.player[id]` difficulty / extraAccessory /
    /// super-cart writes (`MessageBuffer.cs:348-372`, bitsByte24 bit 2 and
    /// bitsByte25 bits 3/4; c2660/c2661).
    pub fn set_slot_identity_flags(
        &self,
        id: u32,
        difficulty: i32,
        extra_accessory: bool,
        unlocked_super_cart: bool,
        enabled_super_cart: bool,
    ) {
        if let Ok(mut s) = self.slots.lock() {
            if let Some(c) = s.get_mut(&id) {
                c.difficulty = difficulty;
                c.extra_accessory = extra_accessory;
                c.unlocked_super_cart = unlocked_super_cart;
                c.enabled_super_cart = enabled_super_cart;
            }
        }
    }

    /// The server's copy of the peer's difficulty/extraAccessory/super-cart
    /// flags (`(difficulty, extra_accessory, unlocked, enabled)`).
    pub fn slot_identity_flags(&self, id: u32) -> (i32, bool, bool, bool) {
        self.slots
            .lock()
            .ok()
            .and_then(|s| {
                s.get(&id).map(|c| {
                    (c.difficulty, c.extra_accessory, c.unlocked_super_cart, c.enabled_super_cart)
                })
            })
            .unwrap_or((0, false, false, false))
    }

    /// The server's copy of the peer's artisan-bread flag.
    pub fn slot_artisan_bread(&self, id: u32) -> bool {
        self.slots
            .lock()
            .ok()
            .and_then(|s| s.get(&id).map(|c| c.ate_artisan_bread))
            .unwrap_or(false)
    }

    /// The server's `Main.player[id].usedAegisCrystal` etc. writes
    /// (`MessageBuffer.cs:374-380`, bitsByte26, fed by `NetMessage.cs:190-198`
    /// bitsByte22, W4-g90 lane 7) — all seven bits in wire order.
    pub fn set_slot_shimmer_unlocks(&self, id: u32, flags3: BitsByte) {
        if let Ok(mut s) = self.slots.lock() {
            if let Some(c) = s.get_mut(&id) {
                c.shimmer_unlocks = [
                    flags3.get(0),
                    flags3.get(1),
                    flags3.get(2),
                    flags3.get(3),
                    flags3.get(4),
                    flags3.get(5),
                    flags3.get(6),
                ];
            }
        }
    }

    /// The server's copy of all seven shimmer unlocks in C# bitsByte26 order
    /// `(crystal, fruit, arcane, pearl, gummy, ambrosia, artisan bread)` —
    /// bits 0..=6 (`MessageBuffer.cs:374-380`: `usedAegisCrystal`,
    /// `usedAegisFruit`, `usedArcaneCrystal`, `usedGalaxyPearl`,
    /// `usedGummyWorm`, `usedAmbrosia`, `ateArtisanBread`).
    pub fn slot_shimmer_unlocks(&self, id: u32) -> [bool; 7] {
        self.slots
            .lock()
            .ok()
            .and_then(|s| s.get(&id).map(|c| c.shimmer_unlocks))
            .unwrap_or([false; 7])
    }

    /// Stores one peer inventory slot — `Main.player[id].inventory[slot]`
    /// (`MessageBuffer.cs:399-462`'s `slot.Item = item`).
    pub fn set_slot_inventory(&self, id: u32, slot: i16, item: NetItem) {
        if let Ok(mut s) = self.slots.lock() {
            if let Some(c) = s.get_mut(&id) {
                c.inventory.insert(slot, item);
            }
        }
    }

    /// The peer's inventory slots (a snapshot).
    pub fn slot_inventory(&self, id: u32) -> HashMap<i16, NetItem> {
        self.slots
            .lock()
            .ok()
            .and_then(|s| s.get(&id).map(|c| c.inventory.clone()))
            .unwrap_or_default()
    }

    /// All connected slot ids (snapshot for sweeps/iterations).
    pub fn slot_ids(&self) -> Vec<u32> {
        self.slots
            .lock()
            .map(|s| s.keys().copied().collect())
            .unwrap_or_default()
    }

    fn outbox(&self, id: u32) -> Option<Arc<Outbox>> {
        self.clients.lock().ok().and_then(|c| c.get(&id).cloned())
    }

    /// Sends one message to a single slot.
    pub fn send(&self, id: u32, msg: &S2c) {
        if let Some(o) = self.outbox(id) {
            o.push(msg.encode(), false);
        }
    }

    /// The `SendData` default-arm fan-out (`NetMessage.cs:1906-1915`): every
    /// connected slot whose `buffer.broadcast` is open, minus `ignore` — the
    /// `ignoreClient` parameter. The one bypass: a State >= 3 slot still
    /// receives `10 TileBlock` while its sections stream (`:1910`'s
    /// `(broadcast || (State >= 3 && msgType == 10))`). The `34/69` and `13`
    /// arms (`:1801-1812`/`:1868-1878`) are the same predicate without the
    /// bypass — which only ever fires for id 10, so this covers them too.
    fn fanout(&self, msg: &S2c, ignore: Option<u32>) {
        self.fanout_filtered(msg, ignore, None, 0);
    }

    /// The per-message relay arms (`NetMessage.cs:1801-1916`): the `20`
    /// SectionRange filter (`:1813-1822`), the `28` strike filter
    /// (`:1856-1866`) and the `27` projectile filter (`:1879-1904`). `ctx`
    /// carries the entity fields those arms read; `now` is
    /// `Main.GameUpdateCount` for the `IsSectionActive` window. The `23`
    /// arm's skipped-sync counters mutate per NPC and live in the decision
    /// layer (`net_npc_sync::send_state`), which emits targeted sends — a
    /// `23` reaching this fn is a priority one (the death/despawn pushes),
    /// where the C# filter is the plain broadcast gate anyway (`:1824-1854`).
    fn fanout_filtered(&self, msg: &S2c, ignore: Option<u32>, ctx: Option<RelayCtx>, now: u32) {
        let frame = msg.encode();
        let msg_id = msg.msg_id();
        // The `20` arm's `SectionRange((int)Math.Max(number3, number4),
        // number, (int)number2)` — the square's size + first corner
        // (`NetMessage.cs:1817`, the SendTileSquare writer `:549-614`).
        let square = match msg {
            S2c::SectionRange(r) => Some((
                (r.w as i32).max(r.h as i32),
                r.x as i32,
                r.y as i32,
            )),
            _ => None,
        };
        // Collect the target outboxes under the canonical `slots` -> `clients`
        // lock order (the accept registration, reader teardown and
        // `sweep_timeouts` all take them the same way): snapshotting ids alone
        // and later re-looking them up in `clients` would let a broadcast
        // meant for a released slot land in a new peer's outbox that reused
        // the id (c7070).
        let targets: Vec<Arc<Outbox>> = {
            let Ok(s) = self.slots.lock() else {
                return;
            };
            let Ok(c) = self.clients.lock() else {
                return;
            };
            s.iter()
                .filter(|(id, slot)| {
                    if Some(**id) == ignore {
                        return false;
                    }
                    match msg_id {
                        // `:1813-1822` — the 20 arm: broadcast gate +
                        // the four-corner latch test, NO State-3 bypass.
                        // The `:1817` relay gate reads the RAW `SendData`
                        // arguments (pre-clamp origin, full `max(w, h)`),
                        // carried by [`RelayCtx::TileSquare`] when the
                        // caller has them; a ctx-less `20` falls back to
                        // the body's fields.
                        id::SECTION_RANGE => {
                            let square = match ctx {
                                Some(RelayCtx::TileSquare {
                                    size,
                                    first_x,
                                    first_y,
                                }) => Some((size, first_x, first_y)),
                                _ => square,
                            };
                            let Some((size, fx, fy)) = square else {
                                return false;
                            };
                            slot.broadcast && slot_section_range(slot, size, fx, fy)
                        }
                        // `:1856-1866` — the 28 arm: the dead NPC's
                        // strike reaches everyone; a live one only the
                        // section-active clients.
                        id::NPC_STRIKE => match ctx {
                            Some(RelayCtx::Strike { dead, section }) => {
                                slot.broadcast
                                    && (dead
                                        || slot_section_active(slot, section.0, section.1, now))
                            }
                            Some(_) => false,
                            None => false,
                        },
                        // `:1879-1904` — the 27 arm: flag3 bypasses the
                        // section filter; otherwise section-active only.
                        id::PROJECTILE => match ctx {
                            Some(RelayCtx::Projectile {
                                ignores_sections,
                                section,
                            }) => {
                                slot.broadcast
                                    && (ignores_sections
                                        || slot_section_active(slot, section.0, section.1, now))
                            }
                            Some(_) => false,
                            None => false,
                        },
                        // `:1906-1915` — the default arm (and 34/69/13),
                        // plus the `|| msgType == 163` bypass: `ServerInfo`
                        // reaches every connected slot regardless of the
                        // broadcast latch / State-3 gate
                        // (`NetMessage.cs:1910`, AUDIT a14-n17-5).
                        _ => {
                            slot.broadcast
                                || (slot.state >= slot_state::SPAWN_REQUESTED
                                    && msg_id == id::TILE_BLOCK)
                                || msg_id == id::SERVER_INFO
                        }
                    }
                })
                .filter_map(|(id, _)| c.get(id).cloned())
                .collect()
        };
        for o in targets {
            o.push(frame.clone(), false);
        }
    }

    /// Broadcasts to every slot through the `SendData` **default arm**
    /// (`NetMessage.cs:1906-1915`). Not a universal send: ids `27` and `28`
    /// are their own arms (`:1856-1904`) and read a `RelayCtx`, so a ctx-less
    /// call for one of them reaches **no** slot (see `fanout_filtered`). `20`
    /// SectionRange is NOT in that set — its square comes from its own
    /// payload (`NetMessage.cs:1817`), so a ctx-less `20` is delivered through
    /// the four-corner latch exactly like the C# (`:1813-1822`,
    /// AUDIT a14-n17-7). Use [`Self::relay_tile_square`] /
    /// [`Self::relay_projectile`] / [`Self::relay_strike`] for the ctx arms.
    pub fn broadcast(&self, msg: &S2c) {
        self.fanout(msg, None);
    }

    /// Broadcasts to every slot except `except` — the C# `SendData`'s
    /// `ignoreClient` routing (`NetMessage.cs:1790-1918`).
    pub fn broadcast_except(&self, msg: &S2c, except: u32) {
        self.fanout(msg, Some(except));
    }

    /// The `28 DamageNPC` relay (`NetMessage.cs:1856-1866`): every broadcast-
    /// open slot except `ignore`, section-culled unless the NPC died. `now`
    /// is `Main.GameUpdateCount` (`RemoteClient.IsSectionActive`'s clock).
    pub fn relay_strike(&self, msg: &S2c, ignore: u32, ctx: RelayCtx, now: u32) {
        self.fanout_filtered(msg, Some(ignore), Some(ctx), now);
    }

    /// The `27 SyncProjectile` relay (`NetMessage.cs:1879-1904`): every
    /// broadcast-open slot except `ignore`, section-culled unless flag3
    /// (`type 12 / projPet / aiStyle 11 / netImportant`). The skipped-flag
    /// motion runs at the caller through `ProjSync::note_broadcast`.
    pub fn relay_projectile(&self, msg: &S2c, ignore: Option<u32>, ctx: RelayCtx, now: u32) {
        self.fanout_filtered(msg, ignore, Some(ctx), now);
    }

    /// The `20 SendTileSquare` fan-out (`NetMessage.cs:1813-1822`): the
    /// square's four corners must land in a section the slot already holds
    /// (`RemoteClient.SectionRange`, `RemoteClient.cs:202-229`, the latch —
    /// NOT the check-time grid).
    /// No ignore at the C# sites (`SendTileSquare` passes `whoAmi = -1`).
    pub fn relay_tile_square(&self, msg: &S2c, ignore: Option<u32>) {
        self.fanout_filtered(msg, ignore, None, 0);
    }

    /// The `20 SendTileSquare` relay with the raw `SendData` arguments
    /// (`NetMessage.cs:1817`): `SectionRange((int)Math.Max(number3, number4),
    /// number, (int)number2)`. The C# `SendTileSquare` writer clamps only its
    /// local copies for the wire body (`NetMessage.cs:549-578`), so the relay
    /// filters on the pre-clamp origin and the full `max(w, h)` size the
    /// caller passed, not the clamped/u8-truncated `20` body fields.
    pub fn relay_tile_square_raw(
        &self,
        msg: &S2c,
        ignore: Option<u32>,
        size: i32,
        first_x: i32,
        first_y: i32,
    ) {
        self.fanout_filtered(
            msg,
            ignore,
            Some(RelayCtx::TileSquare {
                size,
                first_x,
                first_y,
            }),
            0,
        );
    }

    /// Kicks a slot with a `NetworkText.FromKey` reason: the `2 Disconnect`
    /// frame encodes mode 2 with `key` and the literal `subs` (c7071), and is
    /// queued with the close-after flag so it is flushed before the socket
    /// shuts down (`Netplay.cs:266-288`'s `KickClient`: `Write((byte)2);
    /// kickMessage.Serialize(writer);`). C# callers pass `Lang.mp[n]` keys
    /// (`Lang.cs:524`, `LocalizedText.cs:136-139`).
    pub fn kick(&self, id: u32, key: &str) {
        self.kick_args(id, key, &[]);
    }

    /// [`Self::kick`] with `NetworkText.FromKey(key, substitutions)` literal
    /// substitutions (the duplicate-name gate, `MessageBuffer.cs:398`).
    pub fn kick_args(&self, id: u32, key: &str, subs: &[String]) {
        if let Some(o) = self.outbox(id) {
            let reason = DisconnectReason::Key {
                key: key.to_string(),
                subs: subs.to_vec(),
            };
            o.push(S2c::Disconnect(reason).encode(), true);
        }
    }

    /// Drops peers idle for longer than their state's deadline; returns their
    /// ids so the caller can clean up game state (`Main.cs:66425-66438`'s
    /// `TimeOutTimer` terminate, driven by the stamp the readers reset). A
    /// `FRESH` (State 0) slot uses the accelerated 30 s deadline
    /// (`TimeOutTimer += 3` per update at `:66430-66433`); every authenticated
    /// state uses the 120 s one. The C# only requests termination here and
    /// sends no `2 Disconnect` (`:66434-66437`), so the port releases the
    /// socket through a close-only outbox flag instead of a packet
    /// (AUDIT a14-n17-8) — and the accept scan refuses an id whose previous
    /// outbox is still live, so the removed slot is never re-used under a
    /// reader that has not exited yet (AUDIT a14-n17-3).
    pub fn sweep_timeouts(&self) -> Vec<u32> {
        let mut dead = Vec::new();
        let mut closing: Vec<Arc<Outbox>> = Vec::new();
        if let Ok(mut s) = self.slots.lock() {
            // Same slots -> clients lock order as the accept registration
            // and the reader teardown.
            let c = self.clients.lock().ok();
            let now = Instant::now();
            let ids: Vec<u32> = s.keys().copied().collect();
            for id in ids {
                let timed_out = s.get(&id).is_some_and(|c| {
                    let deadline = if c.state == slot_state::FRESH {
                        IDLE_TIMEOUT_FRESH
                    } else {
                        IDLE_TIMEOUT
                    };
                    now.duration_since(c.last_seen) >= deadline
                });
                if timed_out {
                    s.remove(&id);
                    dead.push(id);
                    // Capture the outbox now: once the slot is gone the
                    // old reader can finish and its id be reused, so a
                    // later lookup by id could close the NEW peer's queue
                    // (AUDIT 18/a18-083).
                    if let Some(o) = c.as_ref().and_then(|c| c.get(&id)) {
                        closing.push(Arc::clone(o));
                    }
                }
            }
        }
        // Releases the socket with no packet: the outbox's writer wakes, the
        // socket shuts down and both peer threads exit. No `2 Disconnect` is
        // written (the C# timeout path sends none, `Main.cs:66434-66437`).
        // `hard_close` (not `close`) also drops the queued backlog and shuts
        // the socket down from this thread, so a writer stuck in `write_frame`
        // on a non-reading peer returns instead of leaking the threads and the
        // slot id (`RequestTermination`/`Reset` closes the socket,
        // `RemoteClient.cs:255-264`).
        for o in closing {
            o.hard_close();
        }
        dead
    }

    /// Allocates (or resizes) a slot's section latch grid for a world of the
    /// given dimensions — the C#'s `Netplay.Clients[i].TileSections`
    /// (`RemoteClient.cs:35`), the "which sections this peer already holds"
    /// bookkeeping.
    pub fn ensure_sections(&self, id: u32, world_w: i32, world_h: i32) {
        let want =
            (stream_sections_x(world_w) * stream_sections_y(world_h)).max(0) as usize;
        let w = stream_sections_x(world_w);
        if let Ok(mut s) = self.slots.lock() {
            if let Some(c) = s.get_mut(&id) {
                if c.sections.len() != want || c.sections_w != w {
                    c.sections = vec![false; want];
                    c.sections_w = w;
                    // A width change can keep the same area (e.g. 4x5 -> 5x4);
                    // resetting the stamps with the latch avoids reading a
                    // neighbour's timestamp under the new stride
                    // (`RemoteClient.cs:35-37,202-229`).
                    c.section_check_time = vec![0; want];
                } else if c.section_check_time.len() != want {
                    c.section_check_time = vec![0; want];
                }
            }
        }
    }

    /// `Netplay.ResetSections()` (`Netplay.cs:180-187`): `Array.Clear` every
    /// remote client's `TileSections` latch (the host follow-up of
    /// `WorldGen.StartHardmode`, `WorldGen.cs:32023-32026`) so the transformed
    /// world streams again.
    pub fn reset_sections(&self) {
        if let Ok(mut s) = self.slots.lock() {
            for c in s.values_mut() {
                c.sections.fill(false);
            }
        }
    }

    /// `RemoteClient.SectionRange(size, firstX, firstY)`
    /// (`RemoteClient.cs:202-229`): true when ANY of the square's four corners
    /// lands in a section already streamed to this slot (`TileSections`, the
    /// latch — not the check-time grid). The `SendData(20)` relay filter
    /// (`NetMessage.cs:1817`) passes the clamped `max(w, h)` as the size.
    pub fn section_range(&self, id: u32, size: i32, first_x: i32, first_y: i32) -> bool {
        let Ok(s) = self.slots.lock() else {
            return false;
        };
        let Some(c) = s.get(&id) else {
            return false;
        };
        slot_section_range(c, size, first_x, first_y)
    }

    /// `RemoteClient.IsSectionActive(sectionCoords)`
    /// (`RemoteClient.cs:231-235`): the check-time grid + the 60-tick
    /// `SectionInactiveTime` window — NOT the streamed latch. Coords clamp to
    /// `[0, maxSections]` (`ActiveSections.cs:53-56`); an unallocated or
    /// out-of-grid slot reads inactive.
    pub fn is_section_active(&self, id: u32, sx: i32, sy: i32, now: u32) -> bool {
        let Ok(s) = self.slots.lock() else {
            return false;
        };
        let Some(c) = s.get(&id) else {
            return false;
        };
        slot_section_active(c, sx, sy, now)
    }

    /// The `CheckSection_ForClient` stamp (`RemoteClient.cs:165`):
    /// `TileSectionsCheckTime[i, j] = Main.GameUpdateCount` for every section
    /// in the fluff box around the position — the `IsSectionActive` refresh.
    pub fn mark_section_checked(&self, id: u32, sx: i32, sy: i32, now: u32) {
        let Ok(mut s) = self.slots.lock() else {
            return;
        };
        let Some(c) = s.get_mut(&id) else {
            return;
        };
        let w = c.sections_w;
        if w <= 0 || sx < 0 || sy < 0 {
            return;
        }
        // The C# bounds test is `i < maxSectionsX && j < maxSectionsY`
        // (`RemoteClient.cs:162-165`); the port's grid has no extra edge row, so
        // an at/past-edge coordinate must be rejected rather than aliasing into
        // the next row through the flat index.
        let h = (c.section_check_time.len() / w as usize) as i32;
        if sx >= w || sy >= h {
            return;
        }
        let i = (sy * w + sx) as usize;
        if let Some(t) = c.section_check_time.get_mut(i) {
            *t = now;
        }
    }

    /// W4-g52 — a snapshot of the slot's check-time grid + its width, for
    /// the cadence's per-(client, NPC-section) `IsSectionActive` reads
    /// (`NetMessage.cs:1740`). The decision layer evaluates
    /// `section_active_at(t, now)` off this same-tick snapshot (the stamps
    /// run ahead of the cadence in `net_tick`'s fixed-step loop).
    pub fn section_check_times(&self, id: u32) -> (i32, Vec<u32>) {
        self.slots
            .lock()
            .ok()
            .and_then(|s| {
                s.get(&id)
                    .map(|c| (c.sections_w, c.section_check_time.clone()))
            })
            .unwrap_or((0, Vec::new()))
    }

    /// Whether the section at `(sx, sy)` was already streamed to this slot.
    pub fn is_section_sent(&self, id: u32, sx: i32, sy: i32) -> bool {
        let w = self
            .slots
            .lock()
            .ok()
            .and_then(|s| s.get(&id).map(|c| c.sections_w))
            .unwrap_or(0);
        if w == 0 || sx < 0 || sy < 0 || sx >= w {
            return false;
        }
        let i = (sy * w + sx) as usize;
        self.slots
            .lock()
            .ok()
            .and_then(|s| s.get(&id).and_then(|c| c.sections.get(i).copied()))
            .unwrap_or(false)
    }

    /// Locks the section as sent (`SendSection`'s latch, `NetMessage.cs:2707`).
    pub fn mark_section_sent(&self, id: u32, sx: i32, sy: i32) {
        let w = self
            .slots
            .lock()
            .ok()
            .and_then(|s| s.get(&id).map(|c| c.sections_w))
            .unwrap_or(0);
        if w == 0 || sx < 0 || sy < 0 || sx >= w {
            return;
        }
        if let Ok(mut s) = self.slots.lock() {
            if let Some(c) = s.get_mut(&id) {
                let i = (sy * w + sx) as usize;
                if i < c.sections.len() {
                    c.sections[i] = true;
                }
            }
        }
    }
}

/// Hard-close helpers on the peer outbox: the timeout sweep and `Client::drop`
/// must release the socket **synchronously** (the C# `Socket.Close()`,
/// `Netplay.cs:798-805` / `RemoteClient.cs:255-264`), unblocking any writer
/// parked in `write_frame` / reader parked in `read_frame` on the cloned
/// socket handle stored by [`Outbox::attach_socket`].
impl Outbox {
    /// Stores a shutdown handle for the established connection (a `try_clone`
    /// of the peer socket; failures leave the outbox without one).
    fn attach_socket(&self, stream: &TcpStream) {
        if let Ok(clone) = stream.try_clone() {
            if let Ok(mut s) = self.sock.lock() {
                *s = Some(clone);
            }
        }
    }
    /// Closes the outbox **and** the socket: sets `closed`, discards the
    /// queued frames (no backlog is flushed after a timeout/cancel) and calls
    /// `shutdown(Both)` on the stored handle so a blocked `write_all` /
    /// `read_exact` returns immediately.
    fn hard_close(&self) {
        {
            let mut q = self.queue.lock().expect("net outbox lock");
            q.closed = true;
            q.frames.clear();
        }
        if let Ok(s) = self.sock.lock() {
            if let Some(s) = s.as_ref() {
                let _ = s.shutdown(std::net::Shutdown::Both);
            }
        }
        self.cv.notify_all();
    }
}

/// Per-address TCP connect timeout for the background connector. The C#
/// `TcpConnectLoop` (`Netplay.cs:644-676`) runs `TcpSocket.Connect` on the
/// `TCP Client Thread` (`StartTcpClient`, `:902-937`) and the connecting
/// overlay's Cancel sets `Netplay.Disconnect = true` / closes the socket
/// (`Main.cs:49961-49966`), so the game loop never blocks on the dial
/// (AUDIT 18/a18-084).
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// Delay between failed connect attempts. The C# `TcpConnectLoop` retries on
/// every exception while the connecting menu is open (`Netplay.cs:644-676`);
/// it only sleeps 200 ms on OSX, the port paces every platform so a refused
/// loopback dial does not spin a core (the visible behaviour — retry until
/// success or Cancel — matches).
const CONNECT_RETRY_DELAY: Duration = Duration::from_millis(200);

/// One bounded TCP connect attempt per resolved address.
fn connect_with_timeout(addr: &str) -> std::io::Result<TcpStream> {
    use std::net::ToSocketAddrs;
    let addrs: Vec<std::net::SocketAddr> = addr.to_socket_addrs()?.collect();
    let mut last_err = None;
    for a in addrs {
        match TcpStream::connect_timeout(&a, CONNECT_TIMEOUT) {
            Ok(s) => return Ok(s),
            Err(e) => last_err = Some(e),
        }
    }
    Err(last_err.unwrap_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("no addresses resolved for {addr}"),
        )
    }))
}

/// Client side: the reader/writer threads plus the event queue for the game
/// loop (`Netplay.Connection`'s socket pair, `Netplay.cs:447`).
pub struct Client {
    pub events: Receiver<ClientEvent>,
    out: Arc<Outbox>,
}

impl Client {
    /// Starts a client connection **without blocking the caller** (AUDIT
    /// 18/a18-084). The TCP connect runs on a worker thread like the C#
    /// `TCP Client Thread` (`Netplay.cs:621-676`, `:920-926`), so the game
    /// loop stays responsive; each attempt is bounded by [`CONNECT_TIMEOUT`]
    /// and a failed attempt retries after [`CONNECT_RETRY_DELAY`] until the
    /// dial succeeds or the `Client` is dropped — the C# `TcpConnectLoop`
    /// retries on every exception while the connecting menu is open and leaves
    /// on success or Cancel (`Disconnect`, `Netplay.cs:644-676`). Dropping the
    /// `Client` hard-closes the outbox; the connector notices it between
    /// attempts and closes the socket instead of spawning the I/O threads (the
    /// C# Cancel path, `Main.cs:49961-49966`).
    pub fn connect(addr: &str) -> std::io::Result<Client> {
        let (tx, rx) = mpsc::channel();
        let out = Arc::new(Outbox::new());
        let out_connector = out.clone();
        let target = addr.to_string();
        thread::spawn(move || {
            // `Netplay.cs:644-676` `TcpConnectLoop`: retry while the join is
            // active (`!Disconnect` — the port's outbox is only closed by the
            // `Client` drop), leaving on success or cancel.
            let stream = loop {
                if out_connector.is_closed() {
                    return;
                }
                match connect_with_timeout(&target) {
                    Ok(s) => break s,
                    Err(e) => {
                        log::warn!("net: connect to {target} failed: {e}");
                        thread::sleep(CONNECT_RETRY_DELAY);
                    }
                }
            };
            if out_connector.is_closed() {
                // Cancelled while the connect was in flight.
                let _ = stream.shutdown(std::net::Shutdown::Both);
                return;
            }
            let _ = stream.set_nodelay(true);
            // The shutdown handle for `Client::drop`'s hard close — a writer
            // parked in `write_frame` wakes when the socket shuts down.
            out_connector.attach_socket(&stream);
            let mut reader = match stream.try_clone() {
                Ok(r) => r,
                Err(e) => {
                    log::warn!("net: connect to {target} failed: {e}");
                    let _ = tx.send(ClientEvent::Closed);
                    return;
                }
            };
            let mut writer = stream;
            let out_writer = out_connector;
            thread::spawn(move || loop {
                let Some((frame, close)) = out_writer.pop() else {
                    // `Drop for Client` closed the outbox: shut the socket down so
                    // the reader clone wakes and the fd is released
                    // (`Netplay.cs:798-805`), AUDIT a14-n17-1.
                    let _ = writer.shutdown(std::net::Shutdown::Both);
                    break;
                };
                if write_frame(&mut writer, &frame).is_err() {
                    // Same teardown as the server writer: close the outbox
                    // and wake the reader clone (`TcpSocket.cs:123-131`,
                    // AUDIT 18/a18-103).
                    out_writer.close();
                    let _ = writer.shutdown(std::net::Shutdown::Both);
                    break;
                }
                if close {
                    out_writer.close();
                    let _ = writer.shutdown(std::net::Shutdown::Both);
                    break;
                }
            });
            thread::spawn(move || loop {
                let frame = match read_frame(&mut reader) {
                    Ok(f) => f,
                    // A sub-3 length is a corrupted prefix: the C# `CheckBytes`
                    // catch logs and resets the buffer (`num2 = 0; num = 0`,
                    // `totalData = 0`, `NetMessage.cs:2688-2701`) with the
                    // socket still open, so later bytes frame from offset 0.
                    // Drop the bad header and keep reading; only a real I/O
                    // failure/EOF is a disconnect (AUDIT 18/a18-268).
                    Err(e) if e.kind() == std::io::ErrorKind::InvalidData => {
                        log::warn!("net: host sent an invalid packet length; buffer reset");
                        continue;
                    }
                    Err(_) => {
                        let _ = tx.send(ClientEvent::Closed);
                        break;
                    }
                };
                let msg_id = frame[0];
                // L7-8: an unknown id or a malformed body is logged and skipped,
                // never a disconnect (`MessageBuffer.cs:140-143`,
                // `NetMessage.cs:2659`).
                match S2c::decode(msg_id, &mut NetReader::new(&frame[1..])) {
                    Some(msg) => {
                        if tx.send(ClientEvent::Frame(msg)).is_err() {
                            break;
                        }
                    }
                    None => {
                        log::warn!("net: ignored undecodable message id {msg_id} from host")
                    }
                }
            });
        });
        Ok(Client { events: rx, out })
    }

    pub fn send(&self, msg: &C2s) {
        self.out.push(msg.encode(), false);
    }
}

impl Drop for Client {
    /// Leaving to the menu / cancelling a join drops the role — the C# closes
    /// the socket in `InnerClientLoop`'s finally (`Netplay.cs:798-805`), so the
    /// port must not leave the TCP session alive (AUDIT a14-n17-1).
    fn drop(&mut self) {
        // Hard close: drops the queued frames and calls `shutdown(Both)` on the
        // attached handle so a writer blocked in `write_frame` / reader in
        // `read_frame` return instead of keeping the session alive.
        self.out.hard_close();
    }
}

impl Drop for Server {
    /// The host returning to the menu drops the role; the listening socket
    /// must be released instead of staying bound for the process lifetime
    /// (`Netplay.cs:308-353`), AUDIT a14-n17-12.
    fn drop(&mut self) {
        if !self.stop.load(Ordering::SeqCst) {
            self.stop();
        }
        // c7086: release every active peer too — `stop()` only ends the accept
        // loop, so without this each connected peer's reader/writer thread and
        // socket outlive the `Server` (the C# `RemoteClient.Reset` closes the
        // client socket, `RemoteClient.cs:255-264`). Same slots -> clients lock
        // order as the accept registration and reader teardown.
        let mut closing: Vec<Arc<Outbox>> = Vec::new();
        if let Ok(mut s) = self.slots.lock() {
            if let Ok(mut c) = self.clients.lock() {
                s.clear();
                closing.extend(c.drain().map(|(_, o)| o));
            }
        }
        for o in closing {
            o.hard_close();
        }
    }
}

#[cfg(test)]
mod tests {

    use super::*;

    /// W4-d70 DOC-SWEEP — `PlayerNet::paladin_shield`: the shield flag
    /// re-derives from the synced armour block (`Player.cs:15449-15454`:
    /// `if (currentItem.type == 938 || currentItem.type == 3997 ||
    /// currentItem.type == 3998) { noKnockback = true; if ((float)statLife >
    /// (float)statLifeMax2 * 0.25f) { hasPaladinShield = true; ... } }`, the
    /// `UpdateEquips` 3..10 loop). The 0.25 gate reads the synced
    /// `stat_life_max2` (the port's `13 PlayerState` extension, c7087).
    #[test]
    fn the_paladin_shield_gates_on_stat_life_max2() {
        let mut p = PlayerNet {
            hp: 200,
            max_hp: 400,
            stat_life_max2: 400,
            ..Default::default()
        };
        assert!(!p.paladin_shield(), "no shield worn");
        // Slot 3 of the armour block = wire slot 62.
        p.inventory.insert(
            62,
            NetItem {
                kind: 938,
                stack: 1,
                prefix: 0,
                favorited: false,
                blocked: false,
            },
        );
        assert!(p.paladin_shield(), "938 above the quarter-life gate");
        // The Frozen/Hero shields count too.
        p.inventory.insert(
            62,
            NetItem {
                kind: 3997,
                stack: 1,
                prefix: 0,
                favorited: false,
                blocked: false,
            },
        );
        assert!(p.paladin_shield());
        // At exactly 25% life the strict > refuses
        // (`(float)statLife > (float)statLifeMax2 * 0.25f`, Player.cs:15452).
        p.hp = 100;
        assert!(!p.paladin_shield(), "hp == max/4 is not above it");
        // The gate reads statLifeMax2, not base max_hp: Lifeforce/equipment
        // raise it (1000 + 200 = 1200; hp 290 is below 300 yet above 250).
        p.max_hp = 1000;
        p.stat_life_max2 = 1200;
        p.hp = 290;
        assert!(!p.paladin_shield(), "below 25% of statLifeMax2");
        p.hp = 301;
        assert!(p.paladin_shield(), "above 25% of statLifeMax2");
        // A non-functional armour slot (head, slot 0) does not grant.
        p.hp = 200;
        p.max_hp = 400;
        p.stat_life_max2 = 400;
        p.inventory.remove(&62);
        p.inventory.insert(
            59,
            NetItem {
                kind: 938,
                stack: 1,
                prefix: 0,
                favorited: false,
                blocked: false,
            },
        );
        assert!(!p.paladin_shield(), "the head slot is not functional");
    }

    /// `Player.SpawnX`/`SpawnY` default to -1 (`Player.cs:2460-2462`), so an
    /// unset peer spawn fails `spawn_x >= 0 && spawn_y >= 0` in netglue
    /// instead of snapping to tile (0, 0) (AUDIT 18/a18-201).
    #[test]
    fn player_net_default_spawn_is_unset() {
        let p = PlayerNet::default();
        assert_eq!((p.spawn_x, p.spawn_y), (-1, -1));
    }

    /// W4-d70 DOC-SWEEP — the `13` extension's team/dead fields round-trip.
    #[test]
    fn the_player_state_extension_carries_team_and_dead() {
        let ps = PlayerState {
            player_id: 2,
            team: 4,
            dead: true,
            hp: 0,
            max_hp: 400,
            ..Default::default()
        };
        let frame = S2c::PlayerState(Box::new(ps)).encode();
        let back =
            S2c::decode(frame[2], &mut NetReader::new(&frame[3..])).expect("decode");
        match back {
            S2c::PlayerState(d) => {
                assert_eq!(d.team, 4);
                assert!(d.dead);
                assert_eq!(d.hp, 0);
            }
            other => panic!("wrong message: {other:?}"),
        }
    }

    #[test]
    fn writer_reader_round_trip_primitives() {
        let w = NetWriter::open(id::WORLD_INFO)
            .u8(7)
            .i8(-3)
            .u16(65535)
            .i16(-32768)
            .u32(0xDEAD_BEEF)
            .i32(-123456)
            .u64(0x0123_4567_89AB_CDEF)
            .f32(0.5)
            .f64(-1.25e-9)
            .bool(true)
            .bitsbyte(BitsByte(0b1010_0011))
            .rgb(Rgb(1, 2, 3))
            .str("héllo 世界")
            .bytes(&[9, 8, 7])
            .finish();
        // The frame is [len][id][body]: len covers everything, id at 2.
        assert_eq!(w[2], id::WORLD_INFO);
        assert_eq!(u16::from_le_bytes([w[0], w[1]]), w.len() as u16);
        let body = &w[3..];
        let mut r = NetReader::new(body);
        assert_eq!(r.u8(), Some(7));
        assert_eq!(r.i8(), Some(-3));
        assert_eq!(r.u16(), Some(65535));
        assert_eq!(r.i16(), Some(-32768));
        assert_eq!(r.u32(), Some(0xDEAD_BEEF));
        assert_eq!(r.i32(), Some(-123456));
        assert_eq!(r.u64(), Some(0x0123_4567_89AB_CDEF));
        assert_eq!(r.f32(), Some(0.5));
        assert_eq!(r.f64(), Some(-1.25e-9));
        assert_eq!(r.bool(), Some(true));
        assert_eq!(r.bitsbyte(), Some(BitsByte(0b1010_0011)));
        assert_eq!(r.rgb(), Some(Rgb(1, 2, 3)));
        assert_eq!(r.str().as_deref(), Some("héllo 世界"));
        assert_eq!(r.bytes(), Some(vec![9, 8, 7]));
        // The body is fully consumed: one more read past it fails.
        assert!(r.u8().is_none());
    }

    #[test]
    fn long_string_uses_seven_bit_length() {
        let s = "x".repeat(600);
        let w = NetWriter::open(id::CONNECT).str(&s).finish();
        // 600 needs two 7-bit bytes (0x80|0x58, 0x04).
        assert_eq!(&w[3..5], &[0xD8, 0x04]);
        let mut r = NetReader::new(&w[3..]);
        assert_eq!(r.str().as_deref(), Some(s.as_str()));
    }

    #[test]
    fn truncated_body_decodes_to_none() {
        let mut r = NetReader::new(&[]);
        assert!(r.u32().is_none());
        assert!(r.str().is_none());
        // A 7-bit length that never terminates is also malformed.
        let mut r = NetReader::new(&[0x80, 0x80]);
        assert!(r.str().is_none());
    }

    #[test]
    fn player_info_round_trip() {
        let pi = PlayerInfo {
            player_id: 3,
            skin_variant: 1,
            voice_variant: 2,
            voice_pitch_offset: -0.5,
            hair: 12,
            name: "Rusty".into(),
            hair_dye: 7,
            hide_visible_accessory: 0b1010_1010,
            hide_misc: 3,
            hair_color: Rgb(1, 2, 3),
            skin_color: Rgb(4, 5, 6),
            eye_color: Rgb(7, 8, 9),
            shirt_color: Rgb(10, 11, 12),
            under_shirt_color: Rgb(13, 14, 15),
            pants_color: Rgb(16, 17, 18),
            shoe_color: Rgb(19, 20, 21),
            flags1: BitsByte(0b1101),
            flags2: BitsByte(0b0110),
            flags3: BitsByte(0x80),
        };
        let w = NetWriter::open(id::PLAYER_INFO);
        let body = pi.write_to(w).finish();
        let mut r = NetReader::new(&body[3..]);
        let back = PlayerInfo::read_from(&mut r).expect("player info");
        assert_eq!(back, pi);
    }

    /// W4-g90 lane 7: all seven shimmer-unlock bits ride flags3 at their C#
    /// positions (`NetMessage.cs:190-198` write / `MessageBuffer.cs:373-380`
    /// read): 0 crystal, 1 fruit, 2 arcane, 3 pearl, 4 gummy, 5 ambrosia,
    /// 6 artisan bread. The wire round-trips the whole byte; the slot copy
    /// keeps all seven bits in the read order.
    #[test]
    fn w4_g90_the_shimmer_unlock_bits_ride_flags3() {
        let mut pi = PlayerInfo::with_name(2, "Sandy");
        pi.flags3.set(0, true); // usedAegisCrystal
        pi.flags3.set(1, true); // usedAegisFruit
        pi.flags3.set(3, true); // usedGalaxyPearl
        pi.flags3.set(5, true); // usedAmbrosia
        pi.flags3.set(6, true); // ateArtisanBread
        let w = NetWriter::open(id::PLAYER_INFO);
        let body = pi.write_to(w).finish();
        let mut r = NetReader::new(&body[3..]);
        let back = PlayerInfo::read_from(&mut r).expect("player info");
        assert!(back.flags3.get(0), "bit 0 (`NetMessage.cs:191`)");
        assert!(back.flags3.get(1), "bit 1 (`:192`)");
        assert!(!back.flags3.get(2), "bit 2 (`:193`)");
        assert!(back.flags3.get(3), "bit 3 (`:194`)");
        assert!(!back.flags3.get(4), "bit 4 (`:195`)");
        assert!(back.flags3.get(5), "bit 5 (`:196`)");
        assert!(back.flags3.get(6), "bit 6 (`:197`)");
        // The server slot copy (`MessageBuffer.cs:374-380`'s seven reads):
        // an unknown id is a no-op setter / all-false getter (the fresh-slot
        // state); the live-slot path rides the identity dispatch.
        let server = Server::start(0, String::new()).expect("the loopback server");
        assert_eq!(server.slot_shimmer_unlocks(99), [false; 7]);
        server.set_slot_shimmer_unlocks(99, back.flags3); // unknown id: no-op
        assert_eq!(server.slot_shimmer_unlocks(99), [false; 7]);
    }

    /// The `case 4` read-side clamps (`MessageBuffer.cs:322-337`), verbatim:
    /// skinVariant → 0..11, voiceVariant → 1..4, NaN pitch → 0 then ±1,
    /// hair ≥ 228 → 0, name trimmed.
    #[test]
    fn w4_d96_player_info_read_clamps() {
        let mut pi = PlayerInfo::with_name(3, "  Rusty  ");
        pi.skin_variant = 200;
        pi.voice_variant = 9;
        pi.voice_pitch_offset = 2.5;
        pi.hair = 250;
        let body = pi.write_to(NetWriter::open(id::PLAYER_INFO)).finish();
        let back = PlayerInfo::read_from(&mut NetReader::new(&body[3..])).expect("decode");
        assert_eq!(back.skin_variant, 11); // PlayerVariantID.Count - 1
        assert_eq!(back.voice_variant, 4);
        assert_eq!(back.voice_pitch_offset, 1.0);
        assert_eq!(back.hair, 0);
        assert_eq!(back.name, "Rusty");
        // voiceVariant 0 clamps UP to 1 (`Utils.Clamp(voiceVariant, 1, 4)`).
        let mut zero = PlayerInfo::with_name(3, "Ann");
        zero.voice_variant = 0;
        let body = zero.write_to(NetWriter::open(id::PLAYER_INFO)).finish();
        let back = PlayerInfo::read_from(&mut NetReader::new(&body[3..])).expect("decode");
        assert_eq!(back.voice_variant, 1);
        // A NaN pitch normalises to 0 before the clamp (`:327-331`).
        let mut nan = PlayerInfo::with_name(3, "Ann");
        nan.voice_pitch_offset = f32::NAN;
        let body = nan.write_to(NetWriter::open(id::PLAYER_INFO)).finish();
        let back = PlayerInfo::read_from(&mut NetReader::new(&body[3..])).expect("decode");
        assert_eq!(back.voice_pitch_offset, 0.0);
    }

    #[test]
    fn world_info_round_trip() {
        let wi = WorldInfo {
            time: 13500,
            day_time: true,
            blood_moon: false,
            eclipse: true,
            moon_phase: 4,
            max_tiles_x: 4000,
            max_tiles_y: 1200,
            spawn_tile_x: 2025,
            spawn_tile_y: 300,
            world_surface: 350,
            rock_layer: 500,
            world_id: 7,
            world_name: "Testworld".into(),
            game_mode: 0,
            unique_id: [9; 16],
            generator_version: 0x0102_0304_0506_0708,
            moon_type: 3,
            backgrounds: std::array::from_fn(|i| (i + 1) as u8),
            ice_back_style: 1,
            jungle_back_style: 2,
            hell_back_style: 1,
            wind_speed_target: 0.4,
            num_clouds: 120,
            tree_x: [11, 22, 33],
            tree_style: [1, 2, 3, 4],
            cave_back_x: [44, 55, 66],
            cave_back_style: [2, 1, 2, 1],
            tree_tops: [7; TREE_TOPS_BYTES],
            max_raining: 0.25,
            world_flags: std::array::from_fn(|i| BitsByte(i as u8)),
            sundial_cooldown: 2,
            moondial_cooldown: 1,
            saved_ore_tiers: [1, 2, 3, 4, 5, 6, 7],
            invasion_type: 3,
            lobby_id: 0,
            sandstorm_severity: 0.75,
            extra_spawn_points: vec![(10, 20), (30, 40)],
            dungeon_x: 123,
            dungeon_y: 456,
        };
        let body = wi.write_to(NetWriter::open(id::WORLD_INFO)).finish();
        let mut r = NetReader::new(&body[3..]);
        let back = WorldInfo::read_from(&mut r).expect("world info");
        assert_eq!(back, wi);
    }

    /// L7-1: the world-flag block is exactly **11** bytes (`bitsByte4` ..
    /// `bitsByte14`, `NetMessage.cs:287-392` / `MessageBuffer.cs:560-635`),
    /// immediately followed by `sundialCooldown`/`moondialCooldown`. The port
    /// used to write/read 14, so three phantom bytes sat right before the
    /// dial pair and shifted the whole tail of any C#-shaped packet.
    #[test]
    fn world_info_writes_eleven_flag_bytes() {
        let flags: [BitsByte; 11] = std::array::from_fn(|i| BitsByte(i as u8 + 1));
        let wi = WorldInfo {
            time: 1,
            day_time: true,
            blood_moon: false,
            eclipse: false,
            moon_phase: 0,
            max_tiles_x: 4200,
            max_tiles_y: 1200,
            spawn_tile_x: 100,
            spawn_tile_y: 100,
            world_surface: 200,
            rock_layer: 300,
            world_id: 9,
            world_name: "flags".into(),
            game_mode: 0,
            unique_id: [0; 16],
            generator_version: 0,
            moon_type: 0,
            backgrounds: [0; 13],
            ice_back_style: 0,
            jungle_back_style: 0,
            hell_back_style: 0,
            wind_speed_target: 0.0,
            num_clouds: 0,
            tree_x: [0; 3],
            tree_style: [0; 4],
            cave_back_x: [0; 3],
            cave_back_style: [0; 4],
            tree_tops: [0; TREE_TOPS_BYTES],
            max_raining: 0.0,
            world_flags: flags,
            sundial_cooldown: 7,
            moondial_cooldown: 9,
            saved_ore_tiers: [1; 7],
            invasion_type: 0,
            lobby_id: 0,
            sandstorm_severity: 0.0,
            extra_spawn_points: vec![],
            dungeon_x: 0,
            dungeon_y: 0,
        };
        let body = wi.write_to(NetWriter::open(id::WORLD_INFO)).finish();
        let payload = &body[3..];
        // After the flag block: sundial+moondial (2) + ores (14) + invasion
        // (1) + lobby (8) + sandstorm (4) + spawn count (1) + dungeon (4).
        const TAIL: usize = 2 + 14 + 1 + 8 + 4 + 1 + 4;
        let tail = payload.len() - TAIL;
        let wire_flags: Vec<u8> = payload[tail - 11..tail].to_vec();
        assert_eq!(wire_flags, (1..=11).collect::<Vec<u8>>());
        assert_eq!(payload[tail], 7, "sundial sits right after the 11 flags");
        assert_eq!(payload[tail + 1], 9, "moondial follows sundial");
        let back = WorldInfo::read_from(&mut NetReader::new(payload)).expect("decode");
        assert_eq!(back.world_flags, flags);
        assert_eq!(back.sundial_cooldown, 7);
        assert_eq!(back.moondial_cooldown, 9);
    }

    /// L7-3: the `10` body carries the chest names, sign texts and save-form
    /// tile entities after the record run (`NetMessage.cs:2330-2352`).
    #[test]
    fn tile_block_trailer_round_trips() {
        use tr_core::tile_entities::{TeData, TeKind, TileEntity};
        let block = TileBlock {
            x: 12,
            y: 34,
            w: 2,
            h: 1,
            records: vec![blank_tile_record(), blank_tile_record()],
            chests: vec![BlockChest {
                index: 3,
                x: 12,
                y: 34,
                name: "Loot".into(),
            }],
            signs: vec![BlockSign {
                index: 5,
                x: 13,
                y: 34,
                text: "hello".into(),
            }],
            tile_entities: vec![TileEntity {
                id: 7,
                x: 12,
                y: 34,
                kind: TeKind::TrainingDummy,
                data: TeData::Dummy(9),
            }],
        };
        let frame = block.frame();
        let mut r = NetReader::new(&frame[3..]);
        let back = TileBlock::decode_from(&mut r).expect("tile block");
        assert_eq!(back, block);
    }

    /// AUDIT 18/a18-082: a `10` frame over the u16 cap is dropped (empty
    /// frame, like `NetWriter::finish`), never a panic — `SendData` throws
    /// `Maximum packet length exceeded` (`NetMessage.cs:1782-1786`),
    /// `TrySendData` (`:70-81`) and `SendSection` (`:2852-2870`) catch it.
    #[test]
    fn tile_block_over_the_frame_cap_is_a_logged_drop_not_a_panic() {
        let small = TileBlock {
            x: 0,
            y: 0,
            w: 1,
            h: 1,
            records: vec![blank_tile_record()],
            chests: Vec::new(),
            signs: Vec::new(),
            tile_entities: Vec::new(),
        };
        let frame = small.frame();
        assert!(!frame.is_empty());
        assert_eq!(&frame[0..2], &(frame.len() as u16).to_le_bytes());
        assert_eq!(frame[2], id::TILE_BLOCK);
        // An incompressible ~150 KB chest name pushes the deflate blob past
        // MAX_PACKET (u16::MAX).
        let mut seed = 0x1234_5678u32;
        let mut name = String::with_capacity(150_000);
        for _ in 0..150_000 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            name.push((32 + (seed >> 24) % 95) as u8 as char);
        }
        let huge = TileBlock {
            chests: vec![BlockChest {
                index: 1,
                x: 0,
                y: 0,
                name,
            }],
            ..small
        };
        let dropped = huge.frame();
        assert!(dropped.is_empty(), "over-cap tile block is an empty frame");
        assert!(S2c::TileBlock(Box::new(huge)).encode().is_empty());
    }

    /// AUDIT 18/a18-216 / a18-270: the `10` RLE run follows
    /// `Tile.isTheSameAs` (`Tile.cs:155-200`) plus the candidate-tile
    /// `AllowsSaveCompressionBatching` gate (`NetMessage.cs:2036`).
    #[test]
    fn tile_block_rle_matches_tile_is_the_same_as() {
        use flate2::read::DeflateDecoder;
        use std::io::Read;

        let base = blank_tile_record();
        let pack = |records: Vec<TileRecord>| -> Vec<u8> {
            TileBlock {
                x: 0,
                y: 0,
                w: records.len() as i16,
                h: 1,
                records,
                chests: Vec::new(),
                signs: Vec::new(),
                tile_entities: Vec::new(),
            }
            .frame()
        };
        // Counts the records the compressor actually emitted by inflating
        // the deflate body (one record per run; repeats ride the `b` byte).
        let run_count = |frame: &[u8]| -> usize {
            let mut inner = Vec::new();
            DeflateDecoder::new(&frame[3..])
                .read_to_end(&mut inner)
                .expect("inflate");
            let mut r = NetReader::new(&inner);
            let _ = (r.i32().expect("x"), r.i32().expect("y"));
            let w = r.i16().expect("w") as usize;
            let h = r.i16().expect("h") as usize;
            let mut produced = 0usize;
            let mut runs = 0usize;
            while produced < w * h {
                let (_rec, b0) = read_record(&mut r).expect("record");
                let repeat = match (b0 & 0xC0) >> 6 {
                    0 => 0,
                    1 => r.u8().expect("repeat8") as usize,
                    _ => r.u16().expect("repeat16") as usize,
                };
                runs += 1;
                produced += repeat + 1;
            }
            runs
        };

        // `wall_frame` is render-only (`bTileHeader2`/`bTileHeader3`): varying
        // it never splits a run (`Tile.cs:155-200` ignores it).
        let walled = |wall_frame: u8| TileRecord { wall: 2, wall_frame, ..base };
        assert!(walled(1).is_the_same_as(&walled(9)));
        assert_eq!(run_count(&pack(vec![walled(1), walled(9), walled(3)])), 1);

        // Inactive tiles ignore `kind` (`Tile.cs:165-175`).
        let off = |kind: u16| TileRecord { active: false, kind, ..base };
        assert!(off(3).is_the_same_as(&off(4)));
        assert_eq!(run_count(&pack(vec![off(3), off(4)])), 1);

        // No liquid: `liquid_kind` is skipped with `bTileHeader`
        // (`Tile.cs:180-190`).
        let dry = |liquid_kind: u8| TileRecord { liquid: 0, liquid_kind, ..base };
        assert!(dry(0).is_the_same_as(&dry(2)));
        assert_eq!(run_count(&pack(vec![dry(0), dry(2)])), 1);
        // With liquid the kind is compared and both kinds round-trip.
        let wet = |liquid_kind: u8| TileRecord { liquid: 100, liquid_kind, ..base };
        assert!(!wet(0).is_the_same_as(&wet(1)));
        assert_eq!(run_count(&pack(vec![wet(0), wet(1)])), 2);

        // Active non-frame-important kinds ignore frameX/frameY; the
        // frame-important 21 (chest) compares them.
        let plain = |fx: i16| TileRecord { active: true, kind: 1, frame_x: fx, ..base };
        assert!(plain(0).is_the_same_as(&plain(36)));
        assert_eq!(run_count(&pack(vec![plain(0), plain(36)])), 1);
        let chest = |fx: i16| TileRecord {
            active: true,
            kind: 21,
            frame_important: true,
            frame_x: fx,
            ..base
        };
        assert!(!chest(0).is_the_same_as(&chest(36)));
        assert_eq!(run_count(&pack(vec![chest(0), chest(36)])), 2);

        // `AllowsSaveCompressionBatching[tile2.type]` (`NetMessage.cs:2036`)
        // gates on the CANDIDATE tile: a non-batchable kind starts its own
        // run, and even an inactive candidate's kind is still read there
        // (`Tile.isTheSameAs` ignores type when inactive, the table does not).
        // c7094: an inactive kind > 255 record sets no type-high bit 0x20 in
        // the always-present flag byte (C# sets `b |= 0x20` only inside
        // `if (tile2.active())`, `NetMessage.cs:2067-2077`).
        let nb = |kind: u16| TileRecord { active: false, kind, ..base };
        let frame520 = pack(vec![nb(520)]);
        let mut inner520 = Vec::new();
        DeflateDecoder::new(&frame520[3..])
            .read_to_end(&mut inner520)
            .expect("inflate");
        let mut r520 = NetReader::new(&inner520);
        let _ = (
            r520.i32().expect("x"),
            r520.i32().expect("y"),
            r520.i16().expect("w"),
            r520.i16().expect("h"),
        );
        let (rec520, b0) = read_record(&mut r520).expect("record");
        assert!(!rec520.active);
        assert_eq!(rec520.kind, 520);
        assert_eq!(b0 & 0x20, 0, "inactive kind > 255 sets no type-high bit");
        assert_eq!(run_count(&pack(vec![nb(520), nb(520)])), 2);
        assert_eq!(
            run_count(&pack(vec![nb(520), nb(1)])),
            1,
            "candidate 1 is batchable"
        );
        assert_eq!(
            run_count(&pack(vec![nb(1), nb(520)])),
            2,
            "candidate 520 is not batchable"
        );
    }

    /// AUDIT 18/a18-100: `TileBlock::decode_from` bounds the deflate
    /// expansion — a tiny bomb blob must be rejected (`None`), not allocated
    /// into gigabytes. The C# `DecompressTileBlock` reads the stream
    /// incrementally (`NetMessage.cs:2355-2369`).
    #[test]
    fn tile_block_decode_rejects_a_deflate_bomb() {
        use flate2::write::DeflateEncoder;
        use flate2::Compression;
        use std::io::Write;
        let zeros = vec![0u8; MAX_TILE_BLOCK_INNER + (1 << 20)];
        let mut enc = DeflateEncoder::new(Vec::new(), Compression::fast());
        enc.write_all(&zeros).expect("deflate");
        let blob = enc.finish().expect("deflate finish");
        // `Compression::fast` encodes the zero run at ~90 KB on the current
        // flate2 backend; the point is that a 9.4 MB expansion compresses to a
        // tiny frame, not the exact ratio of one deflate level.
        assert!(
            blob.len() < 256 * 1024,
            "the bomb compresses small ({} bytes)",
            blob.len()
        );
        assert!(
            TileBlock::decode_from(&mut NetReader::new(&blob)).is_none(),
            "an over-cap inflation is dropped"
        );
    }

    /// L7-4: the `10` record has NO wall-frame byte — a following wall
    /// colour must not be consumed as one.
    #[test]
    fn tile_record_has_no_wall_frame_byte() {
        let rec = TileRecord {
            wall: 2,
            wall_frame: 9,
            wall_paint: 7,
            liquid: 100,
            liquid_kind: 1,
            ..blank_tile_record()
        };
        let back = tile_record_round_trip(rec);
        assert_eq!(back.wall, 2);
        assert_eq!(back.wall_paint, 7, "the wall colour stays aligned");
        assert_eq!(back.liquid, 100);
        assert_eq!(back.liquid_kind, 1);
        assert_eq!(back.wall_frame, 0, "the C# never sends wall_frame");
    }

    /// F1: the `frameX/frameY` pair keys on the global `Main.tileFrameImportant[]`
    /// table (`NetMessage.cs:2192`/`:2437`, `MessageBuffer.cs:1449`), never on a
    /// flag bit. A record whose port-side `frame_important` bool is false (like
    /// the C# writer, which never sets a bit for it) still carries the pair when
    /// the kind is table-important, and the reader recovers it by kind.
    #[test]
    fn tile_record_frame_pair_keys_on_the_global_table() {
        let kind = (0..tr_core::tiledata::TILE_COUNT)
            .find(|&k| k < 256 && tr_core::tileobject::frame_important(k as u16))
            .expect("the generated table has frame-important kinds below 256") as u16;
        let rec = TileRecord {
            active: true,
            kind,
            // The C# writer never encodes this as a bit; leave it false.
            frame_important: false,
            frame_x: 54,
            frame_y: 36,
            ..blank_tile_record()
        };
        let mut out = Vec::new();
        rec.write_into(&mut out, 0);
        // b + kind + frameX + frameY — no extra fourth flag byte (the F1 bit
        // is gone), even though the kind is frame-important.
        assert_eq!(out.len(), 6, "no frame-important bit, no extra flag byte");
        let back = read_record(&mut NetReader::new(&out))
            .expect("tile record")
            .0;
        assert!(back.frame_important, "the reader derives it from the table");
        assert_eq!(back.frame_x, 54);
        assert_eq!(back.frame_y, 36);
    }

    /// F4: the paint byte is only written inside the `active` arm and the
    /// wall-paint byte only inside `wall != 0` (`NetMessage.cs:2203-2221`) —
    /// otherwise the peer never reads the stray byte and the rest of the
    /// section shifts.
    #[test]
    fn tile_record_drops_paint_outside_the_csharp_gates() {
        // Block colour on an inactive tile: the C# cannot send it.
        let mut out = Vec::new();
        let stray = TileRecord {
            paint: 13,
            wall_paint: 7,
            ..blank_tile_record()
        };
        stray.write_into(&mut out, 0);
        assert_eq!(out.len(), 1, "only the empty flag byte");
        let (back, _) = read_record(&mut NetReader::new(&out)).expect("tile record");
        assert_eq!(back.paint, 0);
        assert_eq!(back.wall_paint, 0);

        // Wall colour without a wall: not emitted either.
        let plain_kind = (0..tr_core::tiledata::TILE_COUNT)
            .find(|&k| k < 256 && !tr_core::tileobject::frame_important(k as u16))
            .expect("a non-important kind") as u16;
        let mut out2 = Vec::new();
        let stray2 = TileRecord {
            active: true,
            kind: plain_kind,
            wall: 0,
            wall_paint: 7,
            ..blank_tile_record()
        };
        stray2.write_into(&mut out2, 0);
        assert_eq!(out2.len(), 2, "b + kind only — no wall-colour byte");
        let (back2, _) = read_record(&mut NetReader::new(&out2)).expect("tile record");
        assert_eq!(back2.wall, 0);
        assert_eq!(back2.wall_paint, 0);
    }

    /// F1 (`20`): the square's frame pair keys on the same global table and
    /// the writer no longer spends third-flag-byte bit 4 on it.
    #[test]
    fn section_range_frame_pair_keys_on_the_global_table() {
        let kind = (0..tr_core::tiledata::TILE_COUNT)
            .find(|&k| k < 256 && tr_core::tileobject::frame_important(k as u16))
            .expect("a frame-important kind") as u16;
        let rec = TileRecord {
            active: true,
            kind,
            frame_important: false,
            frame_x: 54,
            frame_y: 36,
            ..blank_tile_record()
        };
        let range = SectionRange {
            x: 0,
            y: 0,
            w: 1,
            h: 1,
            change_type: 0,
            records: vec![rec],
        };
        let frame = range.frame();
        let mut r = NetReader::new(&frame[3..]);
        let back = SectionRange::decode_from(&mut r).expect("section");
        assert!(back.records[0].frame_important);
        assert_eq!(back.records[0].frame_x, 54);
        assert_eq!(back.records[0].frame_y, 36);
        // AUDIT-4 c7053: a present zero still marks the field as set (the C#
        // assigns the byte on the bit, clearing stale paint / liquid type).
        let mut sq = Vec::new();
        sq.extend_from_slice(&0i16.to_le_bytes());
        sq.extend_from_slice(&0i16.to_le_bytes());
        sq.push(1); // w
        sq.push(1); // h
        sq.push(0); // change type
        // f1 active|flag9, f2 paint bit, f3 0, paint 0, kind 1, liquid 0, type 0.
        sq.extend_from_slice(&[0x09, 0x04, 0x00, 0x00, 1, 0, 0, 0]);
        let zeroed = SectionRange::decode_from(&mut NetReader::new(&sq)).expect("range");
        assert!(zeroed.records[0].paint_set && zeroed.records[0].paint == 0);
        assert!(zeroed.records[0].liquid_set && zeroed.records[0].liquid == 0);
    }

    /// AUDIT-4 c7050/c7051: the `0x20` high-type bit is set only inside the
    /// `active()` arm (`NetMessage.cs:2067-2077`), never for an inactive
    /// record that still carries a stale kind > 255.
    #[test]
    fn tile_record_high_type_bit_is_active_only() {
        let inactive = TileRecord {
            active: false,
            kind: 520,
            ..blank_tile_record()
        };
        assert_eq!(inactive.flags_b() & 0x20, 0);
        let mut out = Vec::new();
        inactive.write_into(&mut out, 0);
        assert_eq!(out, vec![0u8], "no type bytes and no 0x20 bit");
        let active = TileRecord {
            active: true,
            kind: 520,
            ..blank_tile_record()
        };
        assert_ne!(active.flags_b() & 0x20, 0);
    }

    /// L7-7 / AUDIT a14-n02-1: a non-literal `NetworkText`'s substitution list
    /// is consumed recursively, the mode is honoured (`Formattable` formats,
    /// `LocalizationKey` resolves) and the following field stays aligned.
    #[test]
    fn network_text_consumes_the_substitution_list() {
        let mut buf = Vec::new();
        // `Mode` is `Literal = 0, Formattable = 1, LocalizationKey = 2`
        // (`Localization/NetworkText.cs:8-13`); the ToString arms are
        // `string.Format` for 1 and `Language.GetTextValue` for 2 (`:139-166`).
        buf.push(1); // Formattable
        write_cs_string(&mut buf, "Key {0} {1}");
        buf.push(2); // two substitutions
        buf.push(0);
        write_cs_string(&mut buf, "first");
        buf.push(2); // nested LocalizationKey
        write_cs_string(&mut buf, "Nested.Key");
        buf.push(1);
        buf.push(0);
        write_cs_string(&mut buf, "deep");
        let sentinel = 0xDEAD_BEEFu32;
        buf.extend_from_slice(&sentinel.to_le_bytes());
        let mut r = NetReader::new(&buf);
        // `string.Format("Key {0} {1}", "first", "Nested.Key")` — the nested
        // key is missing from the table, so `GetTextValue` returns it as-is
        // (`localization/mod.rs`'s `get_text_value` fallback), like the C#.
        assert_eq!(
            NetText::read_from(&mut r).expect("text").resolve(),
            "Key first Nested.Key"
        );
        assert_eq!(r.u32(), Some(sentinel), "the next field is aligned");
    }

    /// c6949/c6950: a `LocalizationKey` NetText is written as mode 2 + key +
    /// substitution list (`NetworkText.cs:57-82`), decoded keeping its key
    /// (`IsFromKey`, `NetworkText.cs:123-130`), resolved on demand; the
    /// `Crossplay.UPNPMessage` substitution is masked when `HidePassword` is
    /// on (`NetworkText.cs:146-165`).
    #[test]
    fn network_text_keeps_mode_key_and_substitutions() {
        use crate::chat::WireText;
        let t = NetText::from_key(
            "LegacyMultiplayer.5",
            vec![WireText::literal("Bob")],
        );
        assert!(t.is_from_key("LegacyMultiplayer.5"));
        assert!(!t.is_from_key("LegacyMultiplayer.1"));
        let body = t.clone().write_to(NetWriter::open(0)).finish()[3..].to_vec();
        assert_eq!(body[0], 2, "mode LocalizationKey");
        let mut r = NetReader::new(&body);
        let back = NetText::read_from(&mut r).expect("keyed text");
        assert_eq!(r.remaining(), 0, "keys and substitutions consumed");
        assert_eq!(back, t);
        assert!(back.is_from_key("LegacyMultiplayer.5"));
        assert_eq!(
            back.resolve(),
            crate::lang::text_args("LegacyMultiplayer.5", &["Bob".to_string()])
        );
        // The Crossplay.UPNPMessage HidePassword mask never leaks the literal
        // substitution (one `*` per UTF-16 unit) when the key resolves.
        let upnp = NetText::from_key(
            "Crossplay.UPNPMessage",
            vec![WireText::literal("secret12")],
        );
        assert!(!upnp.resolve_with(true).contains("secret12"));
        // A literal stays mode 0 (`NetworkText.FromLiteral`).
        let lit = NetText::literal("bye");
        assert_eq!(lit.clone().write_to(NetWriter::open(0)).finish()[3..].to_vec()[0], 0);
        assert_eq!(NetText::read_from(&mut NetReader::new(&[0, 3, b'b', b'y', b'e'])).expect("lit").resolve(), "bye");
    }

    /// L7-9: `132 PlayLegacySound`'s `NetSoundInfo` body.
    #[test]
    fn play_legacy_sound_round_trips() {
        for s in [
            PlayLegacySound {
                x: 1.5,
                y: 2.5,
                sound_index: 7,
                style: None,
                volume: None,
                pitch: None,
            },
            PlayLegacySound {
                x: -3.0,
                y: 4.0,
                sound_index: 300,
                style: Some(5),
                volume: Some(0.5),
                pitch: Some(-0.25),
            },
        ] {
            let body = s.write_to(NetWriter::open(id::PLAY_LEGACY_SOUND)).finish();
            let back = PlayLegacySound::read_from(&mut NetReader::new(&body[3..]))
                .expect("legacy sound");
            assert_eq!(back, s);
        }
    }

    /// L7-11: `Netplay.GetSectionX` truncates toward zero and
    /// `Main.maxSectionsX` floors.
    #[test]
    fn section_math_matches_the_csharp_truncation() {
        assert_eq!(section_x(-1), 0);
        assert_eq!(section_x(199), 0);
        assert_eq!(section_x(200), 1);
        assert_eq!(section_y(-1), 0);
        assert_eq!(sections_x(4200), 21);
        assert_eq!(sections_x(4201), 21, "floor, not round-up");
        assert_eq!(sections_y(1201), 8);
        // The streaming grid includes the partial strip; vanilla sizes divide
        // exactly so it equals the C# floor above.
        assert_eq!(covered_sections_x(4200), 21);
        assert_eq!(covered_sections_x(4201), 22);
        assert_eq!(covered_sections_y(1200), 8);
        assert_eq!(covered_sections_y(1201), 9);
        assert_eq!(covered_sections_x(64), 1, "a mini world still streams");
    }

    /// L7-12: `SendTileSquare`'s origin clamp (`NetMessage.cs:549-580`).
    #[test]
    fn tile_square_origin_clamps_to_the_world() {
        assert_eq!(clamp_tile_square(-5, 10, 2, 2, 4200, 1200), (2, 10, 2, 2));
        assert_eq!(
            clamp_tile_square(5000, 5000, 2, 2, 4200, 1200),
            (4197, 1197, 2, 2)
        );
        assert_eq!(
            clamp_tile_square(100, 200, 0, 0, 4200, 1200),
            (100, 200, 0, 0),
            "a zero-size square keeps its origin"
        );
    }

    fn blank_tile_record() -> TileRecord {
        TileRecord {
            active: false,
            kind: 0,
            frame_important: false,
            frame_x: 0,
            frame_y: 0,
            wall: 0,
            wall_frame: 0,
            liquid: 0,
            liquid_kind: 0,
            half_brick: false,
            slope: 0,
            actuator: false,
            inactive: false,
            paint: 0,
            wall_paint: 0,
            paint_set: false,
            wall_paint_set: false,
            liquid_set: false,
            wires: 0,
            invisible_block: false,
            invisible_wall: false,
            fullbright_block: false,
            fullbright_wall: false,
        }
    }

    fn tile_record_round_trip(rec: TileRecord) -> TileRecord {
        let mut out = Vec::new();
        rec.write_into(&mut out, 0);
        read_record(&mut NetReader::new(&out))
            .expect("tile record")
            .0
    }

    /// L7-5/L7-6: the `10` record's yellow wire, slopes and shimmer.
    #[test]
    fn tile_record_wire4_slope_and_shimmer_round_trip() {
        let base = blank_tile_record();
        // Yellow wire (bit 3) rides the THIRD flag byte's bit 5
        // (`NetMessage.cs:2265-2268` writer `b3 |= 0x20`, reader `:2517`'s
        // `b2 & 0x20`).
        let yellow = tile_record_round_trip(TileRecord { wires: 8, ..base });
        assert_eq!(yellow.wires, 8);
        // Slope 2's shape code is 3 -> `(2 + 1) << 4` = 0x30. Bit 5 of that
        // byte is part of the code, NOT a wire4 (the old decoder's phantom).
        let slope2 = tile_record_round_trip(TileRecord { slope: 2, ..base });
        assert_eq!(slope2.slope, 2);
        assert_eq!(slope2.wires, 0, "slope 2's 0x30 code is not a wire4");
        assert!(!slope2.half_brick);
        let slope3 = tile_record_round_trip(TileRecord { slope: 3, ..base });
        assert_eq!(slope3.slope, 3);
        // Yellow + slope 2 coexist: the wire is in b3, the shape in b2.
        let both = tile_record_round_trip(TileRecord {
            wires: 8,
            slope: 2,
            ..base
        });
        assert_eq!(both.wires, 8);
        assert_eq!(both.slope, 2);
        // Liquid codes (`NetMessage.cs:2222-2242` write, `:2460-2479` read):
        // water 0x08, lava 0x10, honey 0x18, shimmer 0x08 + b3 bit7.
        for (kind, code) in [(0u8, 0x08u8), (1, 0x10), (2, 0x18), (3, 0x08)] {
            let rec = TileRecord {
                liquid: 200,
                liquid_kind: kind,
                ..base
            };
            let mut bytes = Vec::new();
            rec.write_into(&mut bytes, 0);
            assert_eq!(bytes[0] & 0x18, code, "liquid kind {kind} code");
            if kind == 3 {
                assert_eq!(bytes[2] & 0x80, 0x80, "shimmer marker b3 bit7");
            } else {
                assert!(
                    bytes.len() < 3 || bytes[2] & 0x80 == 0,
                    "no shimmer marker on liquid kind {kind}"
                );
            }
            let back = tile_record_round_trip(rec);
            assert_eq!(back.liquid_kind, kind, "liquid kind {kind} round trip");
            assert_eq!(back.liquid, 200);
        }
        // AUDIT 18/a18-282: shimmer overrides the b5 liquid code
        // (`NetMessage.cs:2460-2479`); a hostile b5=3 + shimmer stays
        // shimmer (3), never 5. Bytes: b0 = nested bit + 0x18, b2 = 0x01,
        // b3 = 0x80 (shimmer), then the liquid amount.
        let (shimmer, _) = read_record(&mut NetReader::new(&[0x19, 0x01, 0x80, 100]))
            .expect("shimmer record");
        assert_eq!(shimmer.liquid, 100);
        assert_eq!(shimmer.liquid_kind, 3, "shimmer wins over the b5 code");
        // The plain codes: water 0x08 → 0, lava 0x10 → 1, honey 0x18 → 2.
        for (b0, kind) in [(0x08u8, 0u8), (0x10, 1), (0x18, 2)] {
            let (rec, _) = read_record(&mut NetReader::new(&[b0, 100])).expect("liquid record");
            assert_eq!(rec.liquid, 100);
            assert_eq!(rec.liquid_kind, kind, "b5 code 0x{b0:02x}");
        }
    }


    #[test]
    fn messages_round_trip_through_the_frame() {
        let msgs: Vec<C2s> = vec![
            C2s::Connect("Terraria329".into()),
            C2s::Password("secret".into()),
            C2s::PlayerInfo(PlayerInfo::with_name(5, "Ann")),
            C2s::Inventory {
                player_id: 5,
                slot: 12,
                item: NetItem {
                    kind: 42,
                    stack: 99,
                    prefix: 3,
                    favorited: true,
                    blocked: false,
                },
            },
            C2s::WorldRequest,
            C2s::SpawnRequest(SpawnRequest {
                x: 100,
                y: -50,
                team: 2,
            }),
            C2s::PlayerSpawn(PlayerSpawn {
                player_id: 5,
                x: 1,
                y: 2,
                respawn_timer: 0,
                deaths_pve: 3,
                deaths_pvp: 4,
                team: 1,
                spawn_context: 0,
            }),
            C2s::PlayerActive {
                player_id: 4,
                active: true,
            },
            C2s::PlayerHp {
                player_id: 4,
                hp: 90,
                max_hp: 200,
            },
            C2s::PlayerState(PlayerState::default()),
            C2s::Edit {
                x: 5,
                y: 6,
                kind: 1,
                tile: 7,
                style: 0,
            },
            C2s::Pickup { drop: 3 },
            C2s::NpcStrike(NpcStrike {
                npc: 7,
                generation: 2,
                damage: -13,
                knock_back: 5.5,
                hit_direction: -1,
                crit: true,
            }),
            C2s::Projectile(Box::new(ProjectileState {
                key: projectile_key(3, 42, 9),
                x: 16.0,
                y: -32.5,
                vx: 1.5,
                vy: -2.0,
                kind: 4,
                ai0: Some(0.25),
                ai1: None,
                banner_id: 0,
                damage: 12,
                knock_back: 3.0,
                original_damage: 0,
                ai2: Some(-1.0),
                update_active_only: false,
                force_new: false,
            })),
            C2s::ProjectileDead {
                key: projectile_key(255, 7, 1),
                x: 12.5,
                y: -8.0,
            },
            C2s::MurderPortal { owner: 2, form: 1 },
            C2s::Ping,
            // `31-33`, `46-47`, `50`, `53`, `59` — the message families of
            // S1-E-27 (`MessageBuffer.cs:1943-2058`, `:2439-2470`,
            // `:2529`, `:2647-2659`, `:2764`).
            C2s::ChestOpenRequest(ChestOpenRequest { x: 100, y: 200 }),
            C2s::ChestItem(ChestItem {
                chest: 3,
                slot: 7,
                stack: 99,
                prefix: 2,
                kind: 42,
            }),
            // S1-I-1 wave I: the client's 34 destroy ask (chest 0 on the
            // wire — the writer's else branch, `NetMessage.cs:926`).
            C2s::ChestUpdates(ChestUpdates {
                action: 1,
                x: 100,
                y: 200,
                style: 0,
                chest: 0,
            }),
            // S1-I-1 wave I census remainder: the 35/36 bodies.
            C2s::PlayerHeal(PlayerHeal {
                player_id: 2,
                amount: 20,
            }),
            C2s::PlayerZone(PlayerZone {
                player_id: 2,
                zone1: BitsByte(1),
                zone2: BitsByte(2),
                zone3: BitsByte(4),
                zone4: BitsByte(8),
                zone5: BitsByte(16),
                town_npcs: 3,
            }),
            C2s::PlayerChest(PlayerChest {
                chest: 3,
                x: 100,
                y: 200,
                name_len: 5,
                name: "chest".into(),
            }),
            // `num260 == 0` (`MessageBuffer.cs:2000-2012`): no name follows
            // the length byte.
            C2s::PlayerChest(PlayerChest {
                chest: 3,
                x: 100,
                y: 200,
                name_len: 0,
                name: String::new(),
            }),
            C2s::SignRequest(SignRequest { x: 10, y: 20 }),
            C2s::SignData(SignData {
                sign: 4,
                x: 10,
                y: 20,
                text: "hello".into(),
                sender: 2,
                flags: 0,
            }),
            C2s::PlayerBuffs(PlayerBuffs {
                player_id: 3,
                buffs: vec![1, 2, 24],
            }),
            C2s::HitSwitch(HitSwitch { x: 40, y: 50 }),
            // W4-f11 seam 8.2 — the `19` wiring echo (`NetMessage.cs:543-548`).
            C2s::DoorToggle(DoorToggle { action: 3, x: 100, y: 200, direction: 1 }),
            C2s::DoorToggle(DoorToggle { action: 4, x: -5, y: 300, direction: 0 }),
            C2s::AddNpcBuff(AddNpcBuff {
                npc: 6,
                buff_type: 24,
                time: 300,
            }),
            // `70`/`71` — the bug net's catch/release (S1-P-i36,
            // `MessageBuffer.cs:3184-3203`).
            C2s::CatchNpc { npc: 12 },
            C2s::ReleaseNpc {
                x: 1600,
                y: 3200,
                npc_type: 356,
                style: 5,
            },
        ];
        for msg in &msgs {
            let frame = msg.encode();
            assert!(frame.len() >= MIN_PACKET && frame.len() <= MAX_PACKET);
            assert_eq!(u16::from_le_bytes([frame[0], frame[1]]), frame.len() as u16);
            assert_eq!(frame[2], msg.msg_id());
            let back = C2s::decode(frame[2], &mut NetReader::new(&frame[3..]))
                .unwrap_or_else(|| panic!("decode failed for {:?} (id {})", msg, frame[2]));
            let re = back.encode();
            assert_eq!(re, frame, "re-encode mismatch for {:?}", msg.msg_id());
        }
    }

    #[test]
    fn server_messages_round_trip() {
        let msgs: Vec<S2c> = vec![
            S2c::Disconnect("bye".into()),
            S2c::PasswordRequest,
            S2c::PlayerId { player_id: 7 },
            S2c::PlayerInfo(PlayerInfo::with_name(1, "Bob")),
            S2c::Inventory {
                player_id: 2,
                slot: 3,
                item: NetItem::default(),
            },
            S2c::WorldInfo(Box::new(WorldInfo {
                time: 5,
                day_time: true,
                blood_moon: false,
                eclipse: false,
                moon_phase: 1,
                max_tiles_x: 100,
                max_tiles_y: 200,
                spawn_tile_x: 3,
                spawn_tile_y: 4,
                world_surface: 5,
                rock_layer: 6,
                world_id: 1,
                world_name: "w".into(),
                game_mode: 0,
                unique_id: [0; 16],
                generator_version: 0,
                moon_type: 0,
                backgrounds: [0; 13],
                ice_back_style: 0,
                jungle_back_style: 0,
                hell_back_style: 0,
                wind_speed_target: 0.0,
                num_clouds: 0,
                tree_x: [0; 3],
                tree_style: [0; 4],
                cave_back_x: [0; 3],
                cave_back_style: [0; 4],
                tree_tops: [0; TREE_TOPS_BYTES],
                max_raining: 0.0,
                world_flags: [BitsByte::new(); 11],
                sundial_cooldown: 0,
                moondial_cooldown: 0,
                saved_ore_tiers: [0; 7],
                invasion_type: 0,
                lobby_id: 0,
                sandstorm_severity: 0.0,
                extra_spawn_points: vec![],
                dungeon_x: 0,
                dungeon_y: 0,
            })),
            S2c::Status {
                text: "Receiving world".into(),
                max: 12,
                flags: 0,
            },
            S2c::TileBlock(Box::new(TileBlock {
                x: 0,
                y: 0,
                w: 2,
                h: 1,
                records: vec![
                    TileRecord {
                        active: true,
                        kind: 7,
                        frame_important: false,
                        frame_x: 0,
                        frame_y: 0,
                        wall: 0,
                        wall_frame: 0,
                        liquid: 0,
                        liquid_kind: 0,
                        half_brick: false,
                        slope: 0,
                        actuator: false,
                        inactive: false,
                        paint: 0,
                        wall_paint: 0,
                        paint_set: false,
                        wall_paint_set: false,
                        liquid_set: false,
                        wires: 0,
                        invisible_block: false,
                        invisible_wall: false,
                        fullbright_block: false,
                        fullbright_wall: false,
                    },
                    TileRecord {
                        active: true,
                        kind: 7,
                        frame_important: false,
                        frame_x: 0,
                        frame_y: 0,
                        wall: 0,
                        wall_frame: 0,
                        liquid: 0,
                        liquid_kind: 0,
                        half_brick: false,
                        slope: 0,
                        actuator: false,
                        inactive: false,
                        paint: 0,
                        wall_paint: 0,
                        paint_set: false,
                        wall_paint_set: false,
                        liquid_set: false,
                        wires: 0,
                        invisible_block: false,
                        invisible_wall: false,
                        fullbright_block: false,
                        fullbright_wall: false,
                    },
                ],
                chests: Vec::new(),
                signs: Vec::new(),
                tile_entities: Vec::new(),
            })),
            S2c::InitialSpawn,
            S2c::Ping,
            S2c::PlayerActive {
                player_id: 1,
                active: true,
            },
            // max_hp >= 20: the read side floors it (`MessageBuffer.cs:1159-1162`).
            S2c::PlayerHp {
                player_id: 1,
                hp: 5,
                max_hp: 100,
            },
            S2c::Joined {
                id: 1,
                name: "a".into(),
            },
            S2c::Left { id: 1 },
            S2c::Projectile(Box::new(ProjectileState {
                key: projectile_key(0, 5, 2),
                x: 1.0,
                y: 2.0,
                vx: 0.5,
                vy: -0.5,
                kind: 6,
                ai0: None,
                ai1: Some(1.0),
                banner_id: 3,
                damage: 9,
                knock_back: 0.0,
                original_damage: 9,
                ai2: None,
                update_active_only: false,
                force_new: false,
            })),
            S2c::ProjectileDead {
                key: projectile_key(1, 4, 3),
                x: 8.0,
                y: 9.0,
            },
            S2c::NpcStrike(NpcStrike {
                npc: 3,
                generation: 1,
                damage: 40,
                knock_back: 2.5,
                hit_direction: 1,
                crit: false,
            }),
            S2c::PlayerState(Box::new(PlayerState {
                player_id: 1,
                flags_a: BitsByte(0b0100_0000),
                flags_b: BitsByte(0b0000_0100),
                flags_c: BitsByte::new(),
                flags_d: BitsByte::new(),
                selected_item: 3,
                x: 12.0,
                y: 34.0,
                vx: 0.5,
                vy: -1.0,
                mount_type: 0,
                potion_use: (0.0, 0.0),
                potion_home: (0.0, 0.0),
                camera_target: (0.0, 0.0),
                on_ground: true,
                leg_frame: 2,
                body_frame: 7,
                hp: 80,
                max_hp: 100,
                team: 2,
                dead: false,
                stat_life_max2: 100,
            })),
            // All three conditional tails gated on (`NetMessage.cs:496-514`):
            // mount u16, potion use+home Vector2s, camera Vector2.
            S2c::PlayerState(Box::new(PlayerState {
                player_id: 2,
                flags_a: BitsByte::new(),
                flags_b: BitsByte(0b1000_0100),
                flags_c: BitsByte(0b0100_0000),
                flags_d: BitsByte(0b0010_0000),
                selected_item: 0,
                x: 0.0,
                y: 0.0,
                vx: 2.0,
                vy: 3.0,
                mount_type: 8,
                potion_use: (100.0, 200.0),
                potion_home: (300.0, 400.0),
                camera_target: (500.0, 600.0),
                on_ground: false,
                leg_frame: 0,
                body_frame: 0,
                hp: 100,
                max_hp: 100,
                team: 0,
                dead: false,
                stat_life_max2: 100,
            })),
            // Kind 4 = EyeOfCthulhu (`NPC.cs:8743-8759`, max 2800 HP). The
            // fixture's `life_max` is the kind's base `SetDefaults` row: the
            // codec keeps it as the re-encode width selector only, the apply
            // path resolves the scaled/local `lifeMax` (`MessageBuffer.cs:1662-1682`,
            // `:1709-1712`, AUDIT 4 c7101).
            S2c::NpcInfo(Box::new(NpcInfo {
                slot: 3,
                generation: 2,
                spawn: false,
                kind: 4,
                stats_scaled_for_players: 1,
                x: 64.0,
                y: 96.0,
                vx: 0.0,
                vy: 0.0,
                target: 255,
                dir_right: true,
                dir_y_down: false,
                sprite_right: true,
                life_full: false,
                hp: 40,
                life_max: 2800,
                ai: [0.0; 4],
                spawned_from_statue: false,
                difficulty: 1.0,
                shimmer: false,
                release_owner: 255,
            })),
            // The life width switch: the > 127 and > 32767 arms. Kind 134 =
            // TheDestroyer (max_hp 80000): the codec's re-encode default is
            // the kind row, so the width-4 arm survives the re-encode
            // byte-equality.
            S2c::NpcInfo(Box::new(NpcInfo {
                slot: 4,
                generation: 1,
                spawn: true,
                kind: 134,
                stats_scaled_for_players: 1,
                x: 0.0,
                y: 0.0,
                vx: 0.0,
                vy: 0.0,
                target: 0,
                dir_right: false,
                dir_y_down: true,
                sprite_right: false,
                life_full: false,
                hp: 9000,
                life_max: 80000,
                ai: [0.0; 4],
                spawned_from_statue: false,
                difficulty: 1.0,
                shimmer: false,
                release_owner: 255,
            })),
            S2c::ItemState(Box::new(ItemState {
                slot: 5,
                x: 16.0,
                y: 32.0,
                vx: 1.0,
                vy: -2.0,
                stack: 12,
                prefix: 7,
                kind: 42,
                shimmered: true,
                shimmer_time: 30.0,
                enemy_grab_delay: 100,
                ownership: 0,
            })),
            S2c::ItemState(Box::new(ItemState {
                slot: 6,
                x: 0.0,
                y: 0.0,
                vx: 0.0,
                vy: 0.0,
                stack: 1,
                prefix: 0,
                kind: 1,
                shimmered: false,
                shimmer_time: 0.0,
                enemy_grab_delay: 0,
                ownership: 0,
            })),
            S2c::ItemDead { slot: 9 },
            S2c::NetModule {
                module: 1,
                body: b"hello module".to_vec(),
            },
            S2c::ItemOwner(Box::new(ItemOwner {
                slot: 5,
                reserved_for: 2,
                hold: 15,
                grab_delay_player: 255,
                grab_delay: 100,
                x: 16.0,
                y: 32.0,
            })),
            // The `32/33/47/50/54/59/69/80/155` families (S1-E-27).
            S2c::ChestItem(ChestItem {
                chest: 2,
                slot: 9,
                stack: 250,
                prefix: 1,
                kind: 700,
            }),
            S2c::PlayerChest(PlayerChest {
                chest: 2,
                x: 30,
                y: 40,
                name_len: 3,
                name: "abc".into(),
            }),
            S2c::SignData(SignData {
                sign: 1,
                x: 2,
                y: 3,
                text: "sign".into(),
                sender: 4,
                flags: 1,
            }),
            S2c::PlayerBuffs(PlayerBuffs {
                player_id: 1,
                buffs: vec![5, 26],
            }),
            S2c::NpcBuffs(NpcBuffs {
                npc: 12,
                buffs: vec![(24, 300), (20, 60)],
            }),
            S2c::HitSwitch(HitSwitch { x: -1, y: 400 }),
            // W4-f11 seam 8.2 — the relayed `19` (normalised direction byte).
            S2c::DoorToggle(DoorToggle { action: 0, x: 40, y: 50, direction: 1 }),
            S2c::DoorToggle(DoorToggle { action: 5, x: 40, y: 50, direction: 0 }),
            S2c::PlayerChestIndex(PlayerChestIndex {
                player_id: 3,
                chest: -3,
            }),
            S2c::ChestSize(ChestSize {
                chest: 2,
                size: 40,
            }),
            S2c::ChestName(ChestName {
                chest: 2,
                x: 30,
                y: 40,
                name: "renamed".into(),
            }),
            // S1-I-1 wave I: the 34/81 bodies.
            S2c::ChestUpdates(ChestUpdates {
                action: 4,
                x: 100,
                y: 200,
                style: 2,
                chest: -1,
            }),
            S2c::CombatTextInt(CombatTextInt {
                x: 64.5,
                y: -8.25,
                color: Rgb(100, 255, 100),
                amount: 20,
            }),
            // S1-I-1 wave I census remainder: the 35/36 host relays.
            S2c::PlayerHeal(PlayerHeal {
                player_id: 1,
                amount: -5,
            }),
            S2c::PlayerZone(PlayerZone {
                player_id: 1,
                zone1: BitsByte(255),
                zone2: BitsByte(0),
                zone3: BitsByte(128),
                zone4: BitsByte(1),
                zone5: BitsByte(0),
                town_npcs: 255,
            }),
            // `18 SetTime`: the port stand-in `Time` frame (truncated
            // `(int)time`) decodes into the canonical `SetTime`.
            S2c::Time {
                time: 13500.5,
                day: false,
                sun_mod_y: -2,
                moon_mod_y: 3,
            },
        ];
        for msg in &msgs {
            let frame = msg.encode();
            assert_eq!(u16::from_le_bytes([frame[0], frame[1]]), frame.len() as u16);
            let back = S2c::decode(frame[2], &mut NetReader::new(&frame[3..])).expect("decode");
            // c7101: the codec's `life_max` field is only the re-encode width
            // selector (the pre-scale kind row); C# does not re-derive lifeMax
            // on read — `SetDefaults` (+ `ScaleStats` with the wire difficulty
            // and player count) runs only on a spawn/generation mismatch or a
            // netID change (`MessageBuffer.cs:1662-1682`), an active
            // same-generation NPC keeps its local `lifeMax`, and a `lifeFull`
            // read takes that local scaled `lifeMax` (`:1709-1712`). The apply
            // path resolves it in `netglue::npc_from_net` and the `23` handler
            // (AUDIT 4 c7101; `NPC.cs:8743-8759`).
            if let S2c::NpcInfo(n) = &back {
                let expect = crate::npc::kind_from_wire_id(n.kind)
                    .map(|k| k.max_hp())
                    .unwrap_or(1);
                assert_eq!(
                    n.life_max, expect,
                    "codec re-encode default is the kind's base SetDefaults lifeMax"
                );
            }
            // c7100: re-encoding alone hides the port-only stand-ins that
            // decode into the canonical variant: `Joined`/`Left` ride the
            // two-byte `14 PlayerActive` (no name on the wire:
            // `NetMessage.cs:521-524`, `MessageBuffer.cs:1113-1150`) and
            // `Time` rides `18 SetTime` (`NetMessage.cs:537-542`,
            // `MessageBuffer.cs:1342-1350`). Assert the decoded variant/fields
            // for those and exact fields for every other fixture.
            match (msg, &back) {
                (S2c::Joined { id, .. }, S2c::PlayerActive { player_id, active }) => {
                    assert_eq!((u32::from(*player_id), *active), (*id, true));
                }
                (S2c::Left { id }, S2c::PlayerActive { player_id, active }) => {
                    assert_eq!((u32::from(*player_id), *active), (*id, false));
                }
                (
                    S2c::Time {
                        time,
                        day,
                        sun_mod_y,
                        moon_mod_y,
                    },
                    S2c::SetTime(t),
                ) => {
                    assert_eq!(t.day_time, *day);
                    assert_eq!(t.time, *time as i32);
                    assert_eq!((t.sun_mod_y, t.moon_mod_y), (*sun_mod_y, *moon_mod_y));
                }
                _ => assert_eq!(
                    format!("{back:?}"),
                    format!("{msg:?}"),
                    "decoded message differs from the fixture"
                ),
            }
            assert_eq!(back.encode(), frame);
        }
    }

    /// `CheckBytes` rejects a sub-3 length: it throws `Invalid packet. Message
    /// size too small` (`NetMessage.cs:2664-2667`), the catch logs via
    /// `LogMessageError` and resets `num2 = 0; num = 0` (`:2688-2693`), so
    /// `totalData` becomes 0 (`:2694-2701`) and the socket/read loop stays
    /// alive (AUDIT 18/a18-268). The reader loops (`net.rs` client/server
    /// readers) treat `read_frame`'s `InvalidData` as that buffer reset and
    /// keep reading, so the frame after the 2 garbage bytes still decodes.
    #[test]
    fn short_packet_is_rejected_as_a_framing_error() {
        let mut bytes = 2u16.to_le_bytes().to_vec();
        let valid = S2c::Ping.encode();
        bytes.extend_from_slice(&valid);
        let mut cursor = std::io::Cursor::new(bytes);
        let err = read_frame(&mut cursor).expect_err("a sub-3 length is a framing error");
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
        // Buffer reset, not a disconnect: the following valid frame decodes.
        let next = read_frame(&mut cursor)
            .expect("the reader recovers after discarding the bad length bytes");
        assert_eq!(next, valid[2..], "the frame after the 2 bad bytes decodes");
    }

    /// `Utils.Read7BitEncodedInt` (`Utils.cs:1453-1472`): after four 7-bit
    /// bytes the fifth must be `<= 15` (`if (b > 15) throw FormatException`);
    /// the old reader shifted `b & 0x7F` and silently dropped the top bits
    /// (AUDIT 18/a18-203).
    #[test]
    fn read_u7_rejects_a_fifth_byte_above_15() {
        let max_bytes = [0xFF, 0xFF, 0xFF, 0xFF, 0x0F];
        let mut max = NetReader::new(&max_bytes);
        assert_eq!(max.u7(), Some(u32::MAX));
        let too_big_bytes = [0x80, 0x80, 0x80, 0x80, 0x10];
        let mut too_big = NetReader::new(&too_big_bytes);
        assert_eq!(too_big.u7(), None, "16 > 15 is a malformed 7-bit int");
        let high_bit_bytes = [0x80, 0x80, 0x80, 0x80, 0x80];
        let mut high_bit = NetReader::new(&high_bit_bytes);
        assert_eq!(high_bit.u7(), None);
        let small_bytes = [0xE5, 0x8E, 0x26];
        let mut small = NetReader::new(&small_bytes);
        assert_eq!(small.u7(), Some(624_485));
    }

    /// `Mode.Formattable` uses the shared `string.Format` clone
    /// (`Localization/NetworkText.cs:140-145`): alignment `{0,5}` pads, but
    /// the substitutions are non-IFormattable `NetworkText` objects (`:17`,
    /// `:29-42`), so `{1:N0}` ignores the `:N0` spec and renders "1234"
    /// (AUDIT 4 c7103-c7108). An out-of-range placeholder `{9}` makes
    /// `string.Format` throw `FormatException`, the catch calls
    /// `SetToEmptyLiteral()` and `ToString()` returns `""`
    /// (`NetworkText.cs:171-176`, AUDIT 4 c7105/c7108/c7111/c7112).
    #[test]
    fn formattable_network_text_handles_alignment_and_specs() {
        let subs = vec!["42".to_string(), "1234".to_string()];
        assert_eq!(format_mode_text("[{0,5}] {1:N0}", &subs), "[   42] 1234");
        assert_eq!(format_mode_text("{{0}} {9}", &subs), "");
        // The production NetText path resolves Formattable through the same
        // strict arm (`chat::WireText::resolve`).
        use crate::chat::WireText;
        let t = NetText::from_formattable(
            "{{0}} {9}",
            vec![WireText::literal("42"), WireText::literal("1234")],
        );
        assert_eq!(t.resolve(), "");
    }

    /// `Outbox::close` sets the closed flag under the queue's own mutex and
    /// notifies, so a writer parked in `pop` wakes instead of sleeping forever
    /// (AUDIT 18/a18-014; the C# closes the socket synchronously,
    /// `RemoteClient.cs:255-264`).
    #[test]
    fn outbox_close_wakes_the_writer_and_drains_first() {
        let out = Outbox::new();
        out.push(vec![1, 2, 3], false);
        out.close();
        assert_eq!(out.pop(), Some((vec![1, 2, 3], false)));
        assert_eq!(out.pop(), None);

        let out = Arc::new(Outbox::new());
        let waiter = out.clone();
        let (tx, rx) = mpsc::channel();
        let h = thread::spawn(move || {
            let _ = tx.send(waiter.pop());
        });
        thread::sleep(Duration::from_millis(10));
        out.close();
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(2))
                .expect("close wakes the blocked writer"),
            None
        );
        h.join().expect("waiter thread");
    }

    /// AUDIT 18/a18-084 + c7081/c7082: `Client::connect` hands the TCP dial to
    /// a worker thread (`Netplay.cs:621-676`, `:920-926`); a refused attempt
    /// does NOT surface as `ClientEvent::Closed` while the join is active —
    /// the C# `TcpConnectLoop` keeps retrying until the dial succeeds or the
    /// user cancels (`Netplay.cs:644-676`), which in the port is dropping the
    /// `Client`. A port brought up after the first refusal is connected.
    #[test]
    fn client_connect_retries_until_cancelled_or_connected() {
        // A bound-then-dropped listener gives a loopback port that refuses.
        let l = TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = l.local_addr().expect("addr").to_string();
        drop(l);
        let t0 = Instant::now();
        let client = Client::connect(&addr).expect("connect starts");
        assert!(
            t0.elapsed() < Duration::from_secs(2),
            "connect returns without waiting for the dial"
        );
        // The first attempts are refused: no Closed while the join is active.
        let quiet_until = Instant::now() + Duration::from_millis(300);
        while Instant::now() < quiet_until {
            match client.events.try_recv() {
                Ok(ClientEvent::Closed) => {
                    panic!("a refused attempt must retry, not emit Closed")
                }
                Ok(ClientEvent::Frame(m)) => {
                    panic!("unexpected frame {:?}", m.msg_id())
                }
                Err(mpsc::TryRecvError::Empty) => {
                    thread::sleep(Duration::from_millis(10));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    panic!("the connector gave up on a refused port")
                }
            }
        }
        // Bring the listener up on the same port: the retry loop must connect.
        let l = TcpListener::bind(&addr).expect("rebind the refused port");
        let (tx, rx) = mpsc::channel();
        let accept = thread::spawn(move || {
            let r = l.accept();
            let _ = tx.send(r.is_ok());
        });
        let connected = rx.recv_timeout(Duration::from_secs(5)).unwrap_or(false);
        assert!(connected, "the retry loop connected once the port opened");
        accept.join().expect("accept thread");
    }

    /// AUDIT a14-n01-3: `GetData` drops every frame whose id reaches
    /// `MessageID.Count` (`MessageBuffer.cs:140-143`; 166 at
    /// `MessageID.cs:346`), so the port's internal event stand-ins must ride
    /// reference ids — the retired `INT_*` 201-205 were silently unreadable.
    #[test]
    fn internal_event_stand_ins_ride_reference_ids() {
        assert_eq!(id::PLAYER_ACTIVE, 14);
        assert_eq!(id::SET_TIME, 18);
        assert_eq!(id::TILE_EDIT, 17);
        assert_eq!(id::ITEM_DEAD, 151);
        assert_eq!(id::MESSAGE_ID_COUNT, 166);
        assert_eq!(id::NEVER_CALLED, 0, "MessageID.NeverCalled (MessageID.cs:7)");
        assert_eq!(
            S2c::Joined {
                id: 3,
                name: "x".into(),
            }
            .msg_id(),
            id::PLAYER_ACTIVE
        );
        assert_eq!(S2c::Left { id: 3 }.msg_id(), id::PLAYER_ACTIVE);
        assert_eq!(
            S2c::Time {
                time: 10.0,
                day: true,
                sun_mod_y: 0,
                moon_mod_y: 0,
            }
            .msg_id(),
            id::SET_TIME
        );
        assert_eq!(
            S2c::Edit {
                x: 1,
                y: 2,
                kind: 0,
                tile: 0,
                style: 0,
            }
            .msg_id(),
            id::TILE_EDIT
        );
        assert_eq!(
            S2c::Edit {
                x: 1,
                y: 2,
                kind: 4,
                tile: 3,
                style: 0,
            }
            .msg_id(),
            id::TILE_PAINT
        );
        assert_eq!(
            C2s::Edit {
                x: 1,
                y: 2,
                kind: 3,
                tile: 4,
                style: 0,
            }
            .msg_id(),
            id::TILE_EDIT
        );
        assert_eq!(
            C2s::Edit {
                x: 1,
                y: 2,
                kind: 7,
                tile: 1,
                style: 0,
            }
            .msg_id(),
            id::WALL_PAINT
        );
        assert_eq!(C2s::Pickup { drop: 9 }.msg_id(), id::ITEM_DEAD);

        // Every emitted frame id sits inside the table (`0..166`).
        let frames = [
            S2c::Joined {
                id: 3,
                name: "x".into(),
            }
            .encode(),
            S2c::Left { id: 3 }.encode(),
            S2c::Time {
                time: 10.0,
                day: true,
                sun_mod_y: 0,
                moon_mod_y: 0,
            }
            .encode(),
            S2c::Edit {
                x: 1,
                y: 2,
                kind: 0,
                tile: 0,
                style: 0,
            }
            .encode(),
            C2s::Edit {
                x: 1,
                y: 2,
                kind: 6,
                tile: 2,
                style: 0,
            }
            .encode(),
            C2s::Pickup { drop: 9 }.encode(),
        ];
        for frame in &frames {
            assert!(
                frame[2] < id::MESSAGE_ID_COUNT,
                "wire id {} is outside 0..166",
                frame[2]
            );
        }

        // The bodies are the reference ones, so a frame reads back (through
        // the reference variant) and re-encodes byte-identically.
        let joined = S2c::Joined {
            id: 3,
            name: "x".into(),
        }
        .encode();
        let back = S2c::decode(joined[2], &mut NetReader::new(&joined[3..])).expect("decode");
        assert_eq!(back.encode(), joined);
        assert!(matches!(
            back,
            S2c::PlayerActive {
                player_id: 3,
                active: true
            }
        ));
        let slot = C2s::Pickup { drop: 9 }.encode();
        let back = C2s::decode(slot[2], &mut NetReader::new(&slot[3..])).expect("decode");
        assert!(matches!(back, C2s::Pickup { drop: 9 }));
    }

    /// `MessageID.cs:111` / `:322`: `49` is `InitialSpawn` and `154` is `Ping`.
    /// The port used to name 49 `WORLD_COMPLETE` and never sent 154 at all -
    /// the RTT diagnostic rode `NetModule 2` instead, which in the C# is
    /// `NetPingModule`, the *map* ping relay (`NetworkInitializer.cs:13`).
    #[test]
    fn the_spawn_and_ping_ids_match_the_message_table() {
        assert_eq!(id::INITIAL_SPAWN, 49);
        assert_eq!(id::PING, 154);
        assert_eq!(S2c::InitialSpawn.encode()[2], 49);
        assert_eq!(S2c::Ping.encode()[2], 154);
        assert_eq!(C2s::Ping.encode()[2], 154);
        assert_eq!(S2c::InitialSpawn.msg_id(), id::INITIAL_SPAWN);
        assert_eq!(S2c::Ping.msg_id(), id::PING);
        assert_eq!(C2s::Ping.msg_id(), id::PING);
        // `PlayerSpawnContext.SpawningIntoWorld == 1`: `Player.Spawn` re-sends
        // the context byte (`Player.cs:37578-37581`), so the join answer must
        // carry 1, not `ReviveFromDeath`'s 0.
        let spawn = C2s::PlayerSpawn(PlayerSpawn {
            player_id: 1,
            x: 1,
            y: 2,
            respawn_timer: 0,
            deaths_pve: 0,
            deaths_pvp: 0,
            team: 0,
            spawn_context: 1,
        })
        .encode();
        assert_eq!(*spawn.last().unwrap(), 1u8, "the spawn context byte");
        let back = C2s::decode(spawn[2], &mut NetReader::new(&spawn[3..])).expect("decode");
        match back {
            C2s::PlayerSpawn(s) => assert_eq!(s.spawn_context, 1),
            other => panic!("expected 12 PlayerSpawn, got {:?}", other.msg_id()),
        }
    }

    /// `97`/`98` (`MessageBuffer.cs:3652-3662`): both bodies are one
    /// `(short)number`, and the ids land at the right bytes.
    #[test]
    fn the_achievement_messages_round_trip() {
        let k = S2c::NpcKilled { npc: 4 }.encode();
        assert_eq!(k[2], 97);
        assert_eq!(&k[3..], &4i16.to_le_bytes());
        match S2c::decode(k[2], &mut NetReader::new(&k[3..])).expect("decode") {
            S2c::NpcKilled { npc } => assert_eq!(npc, 4),
            other => panic!("expected 97, got {:?}", other.msg_id()),
        }
        let p = S2c::ProgressionEvent { event_id: 29 }.encode();
        assert_eq!(p[2], 98);
        assert_eq!(&p[3..], &29i16.to_le_bytes());
        match S2c::decode(p[2], &mut NetReader::new(&p[3..])).expect("decode") {
            S2c::ProgressionEvent { event_id } => assert_eq!(event_id, 29),
            other => panic!("expected 98, got {:?}", other.msg_id()),
        }
    }

    // ---- S1-I-1 wave A: per-id round trips for the join bundle ----
    // Each test pins the frame's id byte, the exact C# body bytes
    // (`NetMessage.cs`'s writer arms) and the decode round trip.

    #[test]
    fn s1_i_1_toggle_pvp_round_trips() {
        // `NetMessage.cs:864-866`: (byte)number + Player.hostile.
        let t = TogglePvp {
            player_id: 7,
            hostile: true,
        };
        let f = S2c::TogglePvp(t).encode();
        assert_eq!(f[2], 30);
        assert_eq!(&f[3..], &[7, 1]);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::TogglePvp(d) => assert_eq!(d, t),
            other => panic!("expected 30, got {:?}", other.msg_id()),
        }
        let c = C2s::TogglePvp(t).encode();
        assert_eq!(c[2], 30);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::TogglePvp(d) => assert_eq!(d, t),
            other => panic!("expected 30, got {:?}", other.msg_id()),
        }
    }

    #[test]
    fn s1_i_1_player_mana_round_trips() {
        // `NetMessage.cs:970-974`: (byte)number + (short)statMana + (short)statManaMax.
        let m = PlayerMana {
            player_id: 3,
            mana: 180,
            max_mana: 200,
        };
        let f = S2c::PlayerMana(m).encode();
        assert_eq!(f[2], 42);
        let mut body = vec![3];
        body.extend_from_slice(&180i16.to_le_bytes());
        body.extend_from_slice(&200i16.to_le_bytes());
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::PlayerMana(d) => assert_eq!(d, m),
            other => panic!("expected 42, got {:?}", other.msg_id()),
        }
        let c = C2s::PlayerMana(m).encode();
        assert_eq!(c[2], 42);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::PlayerMana(d) => assert_eq!(d, m),
            other => panic!("expected 42, got {:?}", other.msg_id()),
        }
    }

    #[test]
    fn s1_i_1_team_change_round_trips() {
        // `NetMessage.cs:979-983`: (byte)number + (byte)Player.team.
        let t = TeamChange {
            player_id: 2,
            team: 4,
        };
        let f = S2c::TeamChange(t).encode();
        assert_eq!(f[2], 45);
        assert_eq!(&f[3..], &[2, 4]);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::TeamChange(d) => assert_eq!(d, t),
            other => panic!("expected 45, got {:?}", other.msg_id()),
        }
        let c = C2s::TeamChange(t).encode();
        assert_eq!(c[2], 45);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::TeamChange(d) => assert_eq!(d, t),
            other => panic!("expected 45, got {:?}", other.msg_id()),
        }
    }

    #[test]
    fn s1_i_1_npc_house_round_trips() {
        // `NetMessage.cs:1077-1082`: (short)npc + (short)homeTileX +
        // (short)homeTileY + (byte)householdStatus.
        let h = NpcHouse {
            npc: 17,
            home_x: 4200,
            home_y: 1100,
            status: 2,
        };
        let f = S2c::NpcHouse(h).encode();
        assert_eq!(f[2], 60);
        let mut body = Vec::new();
        body.extend_from_slice(&17i16.to_le_bytes());
        body.extend_from_slice(&4200i16.to_le_bytes());
        body.extend_from_slice(&1100i16.to_le_bytes());
        body.push(2);
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::NpcHouse(d) => assert_eq!(d, h),
            other => panic!("expected 60, got {:?}", other.msg_id()),
        }
    }

    #[test]
    fn s1_i_1_travel_shop_round_trips() {
        // `NetMessage.cs:1144-1151`: TravelShopMaxSlots = 40 shorts
        // (`Main.cs:1878`), no count prefix (`MessageBuffer.cs:3204-3211`).
        let s = TravelShop {
            items: (0..TRAVEL_SHOP_MAX_SLOTS as i16).map(|i| i * 7).collect(),
        };
        let f = S2c::TravelShop(s.clone()).encode();
        assert_eq!(f[2], 72);
        assert_eq!(f.len(), 3 + 2 * TRAVEL_SHOP_MAX_SLOTS);
        let mut body = Vec::new();
        for item in &s.items {
            body.extend_from_slice(&item.to_le_bytes());
        }
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::TravelShop(d) => assert_eq!(d, s),
            other => panic!("expected 72, got {:?}", other.msg_id()),
        }
        // A truncated shop (39 slots) must not decode.
        assert!(S2c::decode(72, &mut NetReader::new(&body[..78])).is_none());
        // The C# writer always emits the fixed 40-entry `Main.travelShop`
        // array (`NetMessage.cs:1144-1151`): a short vector pads with
        // zeros, never a shorter frame (AUDIT 18/a18-215).
        let short = TravelShop {
            items: vec![11, 22],
        };
        let sf = S2c::TravelShop(short).encode();
        assert_eq!(sf.len(), 3 + 2 * TRAVEL_SHOP_MAX_SLOTS);
        assert_eq!(&sf[3..7], &[11, 0, 22, 0]);
        assert!(sf[7..].iter().all(|&b| b == 0), "trailing slots are zero");
    }

    #[test]
    fn s1_i_1_angler_quest_round_trips() {
        // `NetMessage.cs:1155-1160`: (byte)Main.anglerQuest +
        // anglerWhoFinishedToday.Contains(name).
        let q = AnglerQuest {
            quest: 13,
            finished: true,
        };
        let f = S2c::AnglerQuest(q).encode();
        assert_eq!(f[2], 74);
        assert_eq!(&f[3..], &[13, 1]);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::AnglerQuest(d) => assert_eq!(d, q),
            other => panic!("expected 74, got {:?}", other.msg_id()),
        }
    }


    #[test]
    fn s1_i_1_dead_player_round_trips() {
        // `NetMessage.cs:1602-1604`: (byte)number, nothing else.
        let f = S2c::DeadPlayer { player_id: 5 }.encode();
        assert_eq!(f[2], 135);
        assert_eq!(&f[3..], &[5]);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::DeadPlayer { player_id } => assert_eq!(player_id, 5),
            other => panic!("expected 135, got {:?}", other.msg_id()),
        }
    }

    #[test]
    fn s1_i_1_misc_event_value_round_trips() {
        // `NetMessage.cs:1627-1630`: (byte)number + (int)number2; the join
        // bundle's kind 0 is the credits roll (`CreditsRollEvent.cs:27-33`).
        let v = MiscEventValue {
            kind: 0,
            value: 28800,
        };
        let f = S2c::MiscEventValue(v).encode();
        assert_eq!(f[2], 140);
        let mut body = vec![0];
        body.extend_from_slice(&28800i32.to_le_bytes());
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::MiscEventValue(d) => assert_eq!(d, v),
            other => panic!("expected 140, got {:?}", other.msg_id()),
        }
    }


    #[test]
    fn s1_i_1_sync_loadout_round_trips() {
        // `NetMessage.cs:1660-1664`: (byte)number + (byte)CurrentLoadoutIndex
        // + the hideVisibleAccessory ushort (`WriteAccessoryVisibility`,
        // `:1987-1998`: bit i per bool[10] slot).
        let hide: u16 = (1 << 0) | (1 << 3) | (1 << 9);
        let l = SyncLoadout {
            player_id: 4,
            loadout: 2,
            hide_accessory: hide,
        };
        let f = S2c::SyncLoadout(l).encode();
        assert_eq!(f[2], 147);
        let mut body = vec![4, 2];
        body.extend_from_slice(&hide.to_le_bytes());
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::SyncLoadout(d) => assert_eq!(d, l),
            other => panic!("expected 147, got {:?}", other.msg_id()),
        }
        let c = C2s::SyncLoadout(l).encode();
        assert_eq!(c[2], 147);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::SyncLoadout(d) => assert_eq!(d, l),
            other => panic!("expected 147, got {:?}", other.msg_id()),
        }
        // The visibility packing itself: bool[10] -> ushort -> bool[10].
        let mut flags = [false; 10];
        flags[0] = true;
        flags[3] = true;
        flags[9] = true;
        let mut packed: u16 = 0;
        for (i, f) in flags.iter().enumerate() {
            if *f {
                packed |= 1 << i;
            }
        }
        assert_eq!(packed, hide);
        for (i, f) in flags.iter().enumerate() {
            assert_eq!((packed & (1 << i)) != 0, *f);
        }
    }

    #[test]
    fn w4_d99_misc_data_sync_round_trips() {
        // `NetMessage.cs:1019-1022` (case 51), verbatim: (byte)number
        // (subject) then (byte)number2 (kind). Kind 3 = the sundial ask
        // (`Main.cs:6175`, subject Main.myPlayer); the host forces the
        // subject to the sender (`MessageBuffer.cs:2557-2563`) and only
        // kind 2 echoes (`:2570-2573`) — both directions carry the same layout.
        let m = MiscDataSync { player_id: 2, kind: 3 };
        let f = C2s::MiscDataSync(m).encode();
        assert_eq!(f[2], 51);
        assert_eq!(&f[3..], &[2u8, 3]);
        match C2s::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            C2s::MiscDataSync(d) => assert_eq!(d, m),
            other => panic!("expected 51, got {:?}", other.msg_id()),
        }
        // The host's kind-2 rod-sound echo (`MessageBuffer.cs:2570-2573`).
        let echo = MiscDataSync { player_id: 2, kind: 2 };
        let s = S2c::MiscDataSync(echo).encode();
        assert_eq!(s[2], 51);
        assert_eq!(&s[3..], &[2u8, 2]);
        match S2c::decode(s[2], &mut NetReader::new(&s[3..])).expect("decode") {
            S2c::MiscDataSync(d) => assert_eq!(d, echo),
            other => panic!("expected 51, got {:?}", other.msg_id()),
        }
        // Kind 4's subject is an NPC slot (the big mimic smoke,
        // `NPC.cs:77498`) — the byte rides verbatim either way.
        let mimic = MiscDataSync { player_id: 199, kind: 4 };
        let f = S2c::MiscDataSync(mimic).encode();
        assert_eq!(&f[3..], &[199u8, 4]);
    }

    #[test]
    fn w4_d99_spawn_boss_event_round_trips() {
        // `NetMessage.cs:1083-1086` (case 61), verbatim: (short)number (the
        // player to spawn on) + (short)number2 (the selector). Positive =
        // an NPCID boss (Eye of Cthulhu 4, `Player.cs:43782`); negative =
        // the event ladder — pin -19 (slime rain, `Main.cs:64752`) so the
        // sign bit survives the i16 round trip. Client→server only.
        for (player, event) in [(1i16, 4i16), (0, -19), (2, -16)] {
            let e = SpawnBossEvent { player, event };
            let f = C2s::SpawnBossEvent(e).encode();
            assert_eq!(f[2], 61);
            let mut body = Vec::new();
            body.extend_from_slice(&player.to_le_bytes());
            body.extend_from_slice(&event.to_le_bytes());
            assert_eq!(&f[3..], &body);
            match C2s::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
                C2s::SpawnBossEvent(d) => assert_eq!(d, e),
                other => panic!("expected 61, got {:?}", other.msg_id()),
            }
        }
    }
    // ---- W4-d97 (S1-I-1 player-family second half): per-id round trips ----
    // Each test pins the frame's id byte, the exact C# body bytes
    // (`NetMessage.cs`'s writer arms) and the decode round trip.

    // ---- S1-I-1 NPC family, first half (d91): 23/24/27/28/29 ----

    #[test]
    fn s1_i_1_npc_info_verbatim_body() {
        // `NetMessage.cs:692-770` — slot, generation, position, velocity,
        // (ushort)target, flags1, flags2, the flag-gated ai floats, the
        // (short)netID, the width-switched life, the catchable releaseOwner.
        // Kind 1 = Slime (wire `NPCID.BlueSlime`): max_hp 25 → width byte 1; not
        // catchable (vanilla 1). The wire kind is `npc.netID` (`:705`).
        let n = NpcInfo {
            slot: 3,
            generation: 2,
            spawn: false,
            kind: 1,
            stats_scaled_for_players: 1,
            x: 64.0,
            y: 96.0,
            vx: 1.5,
            vy: -2.0,
            target: 255,
            dir_right: true,
            dir_y_down: false,
            sprite_right: true,
            life_full: false,
            hp: 20,
            life_max: 25,
            ai: [0.0, 2.0, 0.0, -1.0],
            spawned_from_statue: false,
            difficulty: 1.0,
            shimmer: false,
            release_owner: 255,
        };
        let f = S2c::NpcInfo(Box::new(n)).encode();
        assert_eq!(f[2], 23);
        let mut expect: Vec<u8> = vec![3, 2];
        expect.extend_from_slice(&64.0f32.to_le_bytes());
        expect.extend_from_slice(&96.0f32.to_le_bytes());
        expect.extend_from_slice(&1.5f32.to_le_bytes());
        expect.extend_from_slice(&(-2.0f32).to_le_bytes());
        expect.extend_from_slice(&255u16.to_le_bytes());
        // flags1: b0 dir + b3 ai[1] + b5 ai[3] + b6 sprite = 0x69.
        expect.push(0x69);
        expect.push(0x00); // flags2: all clear
        expect.extend_from_slice(&2.0f32.to_le_bytes());
        expect.extend_from_slice(&(-1.0f32).to_le_bytes());
        expect.extend_from_slice(&1i16.to_le_bytes());
        expect.push(1); // lifeMax 25 ≤ 127 → sbyte width
        expect.push(20);
        assert_eq!(&f[3..], &expect[..]);
        let back = S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode");
        assert_eq!(back.encode(), f);
        // Full health omits the life block entirely (`:740`).
        let full = NpcInfo { life_full: true, hp: 25, ..n };
        let ff = S2c::NpcInfo(Box::new(full)).encode();
        assert_eq!(ff.len(), f.len() - 2);
        assert_eq!(ff[3 + 20], 0xE9); // flags1 b7 set (body: 2+16+2 header)
    }

    #[test]
    fn s1_i_1_npc_info_width_switch_and_optional_fields() {
        // The width byte keys on lifeMax, NOT life (`NetMessage.cs:742-751`):
        // a 250-max Guide (cs id 22) at hp 200 rides width 2 + a short.
        let guide = NpcInfo {
            slot: 0,
            generation: 1,
            spawn: true,
            kind: 22,
            stats_scaled_for_players: 1,
            x: 0.0,
            y: 0.0,
            vx: 0.0,
            vy: 0.0,
            target: 0,
            dir_right: false,
            dir_y_down: false,
            sprite_right: false,
            life_full: false,
            hp: 200,
            life_max: 250,
            ai: [0.0; 4],
            spawned_from_statue: true,
            difficulty: 2.0,
            shimmer: true,
            release_owner: 255,
        };
        let f = S2c::NpcInfo(Box::new(guide)).encode();
        // flags2: b1 statue + b2 difficulty + b3 spawn + b4 shimmer = 0x1E.
        assert_eq!(f[3 + 21], 0x1E);
        let tail = &f[3 + 22..]; // after flags2: no ai, then netID
        assert_eq!(&tail[..2], &22i16.to_le_bytes());
        assert_eq!(&tail[2..6], &2.0f32.to_le_bytes()); // difficulty
        assert_eq!(tail[6], 2); // lifeMax 250 > 127 → short width
        assert_eq!(&tail[7..9], &200i16.to_le_bytes());
        assert_eq!(tail.len(), 9); // Guide is not catchable
        // > 32767 → width 4 + int (`NetMessage.cs:742-763`). The life
        // block is emitted only when life != lifeMax (`NetMessage.cs:715`,
        // `:740`), so hp 39999 / life_max 40000 (not 40000/40000, which C#
        // would encode with flags1 b7 set and NO life block).
        let big = NpcInfo { kind: -1, hp: 39999, life_max: 40000, ..guide };
        let bf = S2c::NpcInfo(Box::new(big)).encode();
        let bt = &bf[3 + 22..];
        assert_eq!(bt[6], 4);
        assert_eq!(&bt[7..11], &39999i32.to_le_bytes());
        // The catchable trailing byte: cs id 55 = Goldfish
        // (`Main.npcCatchable[55]`, `Main.cs:9331`).
        let fish = NpcInfo { kind: 55, hp: 3, life_max: 5, release_owner: 4, ..guide };
        let ff = S2c::NpcInfo(Box::new(fish)).encode();
        assert_eq!(*ff.last().unwrap(), 4);
        let back = S2c::decode(ff[2], &mut NetReader::new(&ff[3..])).expect("decode");
        assert_eq!(back.encode(), ff);
        // The player-count byte (flags2 b0) is read into
        // `stats_scaled_for_players` (`MessageBuffer.cs:1589-1593`) and the
        // round-trip re-emits it (a14-c01-6).
        let mut body = f[3..].to_vec();
        body[21] |= 0x01; // set flags2 b0
        body.insert(24, 3); // the byte rides after the netID, before difficulty
        let mut r = NetReader::new(&body);
        let d = NpcInfo::read_from(&mut r).expect("decode with player count");
        assert_eq!(d.kind, 22);
        assert_eq!(d.stats_scaled_for_players, 3);
        assert_eq!(d.difficulty, 2.0);
        assert_eq!(d.hp, 200);
    }

    #[test]
    fn s1_i_1_npc_info_sync_anchor_king_slime() {
        // `NPCID.cs:4823`: SyncAnchor[50] = (0.5, 1) — King Slime (cs id
        // 50) is the ONLY anchored kind. The codec carries the RAW wire vector
        // (`NetMessage.cs:697`); the anchor is `Size * SyncAnchor` over the
        // live box (`NetMessage.cs:697` / `MessageBuffer.cs:1687`). The base
        // (`SetDefaults`) King Slime box is 122x115 (`NPC.cs:9430-9431` scaled
        // by `scale = 1.25` at `NPC.cs:17854-17855`).
        let (w, h) = crate::npc::NpcKind::KingSlime.size();
        assert_eq!((w, h), (122.0, 115.0));
        assert_eq!(
            NpcInfo::sync_anchor_px(50, (w, h)),
            (w * 0.5, h),
            "King Slime anchor = live Size * (0.5, 1)"
        );
        assert_eq!(NpcInfo::sync_anchor_px(1, (w, h)), (0.0, 0.0));
        let n = NpcInfo {
            slot: 1,
            generation: 1,
            spawn: false,
            kind: 50,
            stats_scaled_for_players: 1,
            x: 100.0,
            y: 200.0,
            vx: 0.0,
            vy: 0.0,
            target: 255,
            dir_right: true,
            dir_y_down: false,
            sprite_right: true,
            life_full: true,
            hp: 2000,
            life_max: 2000,
            ai: [0.0; 4],
            spawned_from_statue: false,
            difficulty: 1.0,
            shimmer: false,
            release_owner: 255,
        };
        let f = S2c::NpcInfo(Box::new(n)).encode();
        let mut r = NetReader::new(&f[3..]);
        assert_eq!(r.u8(), Some(1));
        assert_eq!(r.u8(), Some(1));
        // The codec does not add the anchor — the builder does (`npc_info_of`).
        assert_eq!(r.f32(), Some(100.0));
        assert_eq!(r.f32(), Some(200.0));
        let back = S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode");
        match &back {
            S2c::NpcInfo(d) => {
                assert_eq!(d.x, 100.0);
                assert_eq!(d.y, 200.0);
            }
            other => panic!("expected 23, got {:?}", other.msg_id()),
        }
        assert_eq!(back.encode(), f);
    }

    /// AUDIT 18/a18-085 / AUDIT 4 c6960-c6977: the SyncAnchor offset rides the
    /// **live** King Slime box (`NetMessage.cs:697` adds `NPC.Size * SyncAnchor`
    /// over the AI_015 box, `MessageBuffer.cs:1687` subtracts it). At half hp
    /// (ratio 0.5) the AI box is `(int)(98 * 1.0) x (int)(92 * 1.0)` = 98x92
    /// (`NPC.cs:43863-43875`), so the anchor is (49, 92), not the full-hp base
    /// box 122x115 -> (61, 115); during the teleport shrink (`num` 0.5..1,
    /// `NPC.cs:43715-43716`, `:43752-43753`) the live box shrinks further.
    #[test]
    fn s1_i_1_npc_info_sync_anchor_king_slime_follows_the_live_size() {
        // Base (`SetDefaults`) box 122x115 -> (61, 115).
        assert_eq!(NpcInfo::sync_anchor_px(50, (122.0, 115.0)), (61.0, 115.0));
        // Half hp AI box 98x92 -> (49, 92).
        assert_eq!(NpcInfo::sync_anchor_px(50, (98.0, 92.0)), (49.0, 92.0));
        // Full hp during the teleport vanish with `num = 0.5`
        // (`NPC.cs:43863-43873`: (int)(98 * 1.25 * 0.5) = 61,
        // (int)(92 * 1.25 * 0.5) = 57) -> (30.5, 57).
        assert_eq!(NpcInfo::sync_anchor_px(50, (61.0, 57.0)), (30.5, 57.0));
        let n = NpcInfo {
            slot: 1,
            generation: 1,
            spawn: false,
            kind: 50,
            stats_scaled_for_players: 1,
            x: 100.0,
            y: 200.0,
            vx: 0.0,
            vy: 0.0,
            target: 255,
            dir_right: true,
            dir_y_down: false,
            sprite_right: true,
            life_full: false,
            hp: 1000,
            life_max: 2000,
            ai: [0.0; 4],
            spawned_from_statue: false,
            difficulty: 1.0,
            shimmer: false,
            release_owner: 255,
        };
        let f = S2c::NpcInfo(Box::new(n)).encode();
        let mut r = NetReader::new(&f[3..]);
        assert_eq!(r.u8(), Some(1));
        assert_eq!(r.u8(), Some(1));
        assert_eq!(r.f32(), Some(100.0));
        assert_eq!(r.f32(), Some(200.0));
        let back = S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode");
        match &back {
            S2c::NpcInfo(d) => {
                assert_eq!(d.x, 100.0);
                assert_eq!(d.y, 200.0);
                assert_eq!(d.hp, 1000);
                assert_eq!(d.life_max, 2000);
            }
            other => panic!("expected 23, got {:?}", other.msg_id()),
        }
        assert_eq!(back.encode(), f);
    }

    #[test]
    fn s1_i_1_projectile_verbatim_body() {
        // `NetMessage.cs:782-850` — key, position, velocity, (short)type,
        // flags1, the optional flags2 (ai[2]), then the flag-gated fields in
        // C# order: ai0, ai1, banner, damage, knockBack, originalDamage, ai2.
        let key = projectile_key(2, 5, 3);
        let p = ProjectileState {
            key,
            x: 10.0,
            y: 20.0,
            vx: 1.0,
            vy: -1.0,
            kind: 7,
            ai0: Some(0.5),
            ai1: None,
            banner_id: 42,
            damage: 15,
            knock_back: 2.5,
            original_damage: 20,
            ai2: Some(-3.0),
            update_active_only: false,
            force_new: false,
        };
        let f = S2c::Projectile(Box::new(p)).encode();
        assert_eq!(f[2], 27);
        let mut expect: Vec<u8> = Vec::new();
        expect.extend_from_slice(&key.to_le_bytes());
        for v in [10.0f32, 20.0, 1.0, -1.0] {
            expect.extend_from_slice(&v.to_le_bytes());
        }
        expect.extend_from_slice(&7i16.to_le_bytes());
        // flags1: b0 ai0 + b2 ai2-present + b3 banner + b4 damage + b5 kb
        // + b6 originalDamage = 0x7D; flags2 = 0x01 (ai[2]).
        expect.push(0x7D);
        expect.push(0x01);
        expect.extend_from_slice(&0.5f32.to_le_bytes());
        expect.extend_from_slice(&42u16.to_le_bytes());
        expect.extend_from_slice(&15i16.to_le_bytes());
        expect.extend_from_slice(&2.5f32.to_le_bytes());
        expect.extend_from_slice(&20i16.to_le_bytes());
        expect.extend_from_slice(&(-3.0f32).to_le_bytes());
        assert_eq!(&f[3..], &expect[..]);
        assert_eq!(S2c::decode(f[2], &mut NetReader::new(&f[3..])).unwrap().encode(), f);
        let c = C2s::Projectile(Box::new(p)).encode();
        assert_eq!(c, f, "27's body is identical in both directions");
        // The all-zero minimal body: no flags2, no conditional fields.
        let bare = ProjectileState {
            ai0: None,
            ai1: None,
            ai2: None,
            update_active_only: false,
            force_new: false,
            banner_id: 0,
            damage: 0,
            knock_back: 0.0,
            original_damage: 0,
            ..p
        };
        let bf = S2c::Projectile(Box::new(bare)).encode();
        assert_eq!(bf.len(), 3 + 4 + 16 + 2 + 1);
        assert_eq!(bf[3 + 22], 0);
        // `NetMessage.cs:792-794,813-816`: presence is `ai[i] != 0f`, so a
        // `Some(0.0)` sets no flag bit, writes no value and no flags2 byte
        // (AUDIT 18/a18-220).
        let zero_ai = ProjectileState {
            ai0: Some(0.0),
            ai1: Some(0.0),
            ai2: Some(0.0),
            ..bare
        };
        let zf = S2c::Projectile(Box::new(zero_ai)).encode();
        assert_eq!(zf.len(), 3 + 4 + 16 + 2 + 1);
        assert_eq!(zf[3 + 22], 0, "Some(0.0) sets no flag bit");
        assert_eq!(
            S2c::decode(zf[2], &mut NetReader::new(&zf[3..]))
                .expect("decode")
                .encode(),
            zf
        );
    }

    #[test]
    fn s1_i_1_npc_strike_verbatim_body() {
        // `NetMessage.cs:852-859` — (byte)slot, generation, (short)damage,
        // knockback float, (byte)(hitDirection + 1), (byte)crit.
        let st = NpcStrike {
            npc: 9,
            generation: 4,
            damage: 37,
            knock_back: 3.5,
            hit_direction: -1,
            crit: true,
        };
        let f = S2c::NpcStrike(st).encode();
        assert_eq!(f[2], 28);
        let mut expect: Vec<u8> = vec![9, 4];
        expect.extend_from_slice(&37i16.to_le_bytes());
        expect.extend_from_slice(&3.5f32.to_le_bytes());
        expect.push(0); // -1 + 1 = 0
        expect.push(1);
        assert_eq!(&f[3..], &expect[..]);
        assert_eq!(S2c::decode(f[2], &mut NetReader::new(&f[3..])).unwrap().encode(), f);
        let c = C2s::NpcStrike(st).encode();
        assert_eq!(c, f);
        // The -1 direction sentinel wraps through the byte (`:849`): the
        // reader's `(byte) - 1` recovers it (`MessageBuffer.cs:1851`).
        let back = NpcStrike::read_from(&mut NetReader::new(&f[3..])).unwrap();
        assert_eq!(back.hit_direction, -1);
        // The instant-kill send rides damage -1 (`NPC.cs:25947`).
        let kill = NpcStrike { damage: -1, crit: false, ..st };
        let kf = C2s::NpcStrike(kill).encode();
        assert_eq!(&kf[5..7], &(-1i16).to_le_bytes());
        assert_eq!(NpcStrike::read_from(&mut NetReader::new(&kf[3..])).unwrap().damage, -1);
        // `MessageBuffer.cs:1872` tests `b15 == 1`: byte 2 is NOT a crit.
        let mut b2 = f[3..].to_vec();
        *b2.last_mut().unwrap() = 2;
        assert!(!NpcStrike::read_from(&mut NetReader::new(&b2)).unwrap().crit);
        // `MessageBuffer.cs:1851`: `int num218 = reader.ReadByte() - 1` is a
        // full-width int (-1..=254), not an `i8` wrap: wire byte 200 -> 199.
        let mut b200 = f[3..].to_vec();
        b200[8] = 200;
        let d = NpcStrike::read_from(&mut NetReader::new(&b200)).unwrap();
        assert_eq!(d.hit_direction, 199, "200 - 1 = 199");
    }

    #[test]
    fn s1_i_1_projectile_dead_verbatim_body() {
        // `NetMessage.cs:860-863` — (int)key + Vector2(number2, number3).
        // The Kill tail sends the entry position (`Projectile.cs:77256`);
        // the owner-lost despawn sends NaN/NaN (`Projectile.cs:16697`).
        let key = projectile_key(1, 4, 3);
        let f = S2c::ProjectileDead { key, x: 8.0, y: 9.0 }.encode();
        assert_eq!(f[2], 29);
        let mut expect: Vec<u8> = Vec::new();
        expect.extend_from_slice(&key.to_le_bytes());
        expect.extend_from_slice(&8.0f32.to_le_bytes());
        expect.extend_from_slice(&9.0f32.to_le_bytes());
        assert_eq!(&f[3..], &expect[..]);
        assert_eq!(S2c::decode(f[2], &mut NetReader::new(&f[3..])).unwrap().encode(), f);
        // The client→host body carries the same position (the entry snapshot).
        let c = C2s::ProjectileDead { key, x: 8.0, y: 9.0 }.encode();
        assert_eq!(c, f);
        let back = C2s::decode(c[2], &mut NetReader::new(&c[3..])).unwrap();
        match back {
            C2s::ProjectileDead { key: k, x, y } => {
                assert_eq!(k, key);
                assert_eq!(x, 8.0);
                assert_eq!(y, 9.0);
            }
            other => panic!("expected 29, got {:?}", other.msg_id()),
        }
        // NaN rides verbatim (the bit pattern, not a canonicalised NaN).
        let nan = C2s::ProjectileDead { key, x: f32::NAN, y: f32::NAN }.encode();
        let mut r = NetReader::new(&nan[3..]);
        assert_eq!(r.i32(), Some(key));
        assert!(r.f32().unwrap().is_nan());
        assert!(r.f32().unwrap().is_nan());
    }

    #[test]
    fn w4_d97_nebula_levelup_request_byte_pin() {
        // `NetMessage.cs:1407-1412`: (byte)number, (ushort)number2, then the
        // two raw floats (`Utils.cs:1376-1380`'s WriteVector2 order X, Y).
        let n = NebulaLevelupRequest {
            player_id: 6,
            buff_type: 179, // the damage booster (`MessageBuffer.cs:3779`)
            x: 4200.5,
            y: 1100.25,
        };
        let mut body = vec![6];
        body.extend_from_slice(&179u16.to_le_bytes());
        body.extend_from_slice(&4200.5f32.to_bits().to_le_bytes());
        body.extend_from_slice(&1100.25f32.to_bits().to_le_bytes());
        let f = C2s::NebulaLevelupRequest(n).encode();
        assert_eq!(f[2], 102);
        assert_eq!(&f[3..], &body);
        match C2s::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            C2s::NebulaLevelupRequest(d) => assert_eq!(d, n),
            other => panic!("expected 102, got {:?}", other.msg_id()),
        }
        // The host relay carries the same bytes (`MessageBuffer.cs:3755`).
        let s = S2c::NebulaLevelupRequest(n).encode();
        assert_eq!(s[2], 102);
        assert_eq!(&s[3..], &body);
        match S2c::decode(s[2], &mut NetReader::new(&s[3..])).expect("decode") {
            S2c::NebulaLevelupRequest(d) => assert_eq!(d, n),
            other => panic!("expected 102, got {:?}", other.msg_id()),
        }
    }

    #[test]
    fn w4_d99_teleport_entity_round_trips() {
        // `NetMessage.cs:1098-1119` (case 65), verbatim: BitsByte27 (bit0/1
        // = kind low bits, bit2 = getPosFromPlayer, bit3 = extraInfo gate),
        // (short)entity, float x, float y, (byte)style, gated (int)extra.
        // Kind 0 with extraInfo 0 writes NO tail (`number7 != 0` gate) —
        // the rod-of-discord send (`Player.cs:45987`, style 1).
        let rod = TeleportEntity {
            entity: 3,
            x: 3200.5,
            y: -64.25,
            style: 1,
            kind: 0,
            get_pos_from_player: false,
            extra_info: None,
        };
        let f = C2s::TeleportEntity(rod).encode();
        assert_eq!(f[2], 65);
        let mut body = vec![0u8]; // flags: kind 0, no bit2, no bit3
        body.extend_from_slice(&3i16.to_le_bytes());
        body.extend_from_slice(&3200.5f32.to_le_bytes());
        body.extend_from_slice(&(-64.25f32).to_le_bytes());
        body.push(1);
        assert_eq!(&f[3..], &body);
        match C2s::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            C2s::TeleportEntity(d) => assert_eq!(d, rod),
            other => panic!("expected 65, got {:?}", other.msg_id()),
        }
        // Kind 2 (player-to-player, `Player.cs:42766`) → bit1 only; the
        // host broadcast (`MessageBuffer.cs:3090`) with a portal color.
        let p2p = TeleportEntity {
            entity: 1,
            x: 100.0,
            y: 200.0,
            style: 4,
            kind: 2,
            get_pos_from_player: true,
            extra_info: Some(5),
        };
        let s = S2c::TeleportEntity(p2p).encode();
        assert_eq!(s[2], 65);
        let mut body = vec![0b1110u8]; // bit1 kind, bit2 getpos, bit3 extra
        body.extend_from_slice(&1i16.to_le_bytes());
        body.extend_from_slice(&100.0f32.to_le_bytes());
        body.extend_from_slice(&200.0f32.to_le_bytes());
        body.push(4);
        body.extend_from_slice(&5i32.to_le_bytes());
        assert_eq!(&s[3..], &body);
        match S2c::decode(s[2], &mut NetReader::new(&s[3..])).expect("decode") {
            S2c::TeleportEntity(d) => assert_eq!(d, p2p),
            other => panic!("expected 65, got {:?}", other.msg_id()),
        }
        // Kind 1 (NPC teleport, `NPC.cs:82036`) → bit0; kind 3 (the client
        // ack, `MessageBuffer.cs:3111-3114`) → bits 0+1.
        for (kind, flags) in [(1u8, 0b0001u8), (3, 0b0011)] {
            let t = TeleportEntity {
                entity: 7,
                x: 0.0,
                y: 0.0,
                style: 2,
                kind,
                get_pos_from_player: false,
                extra_info: None,
            };
            let f = C2s::TeleportEntity(t).encode();
            assert_eq!(f[3], flags);
            match C2s::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
                C2s::TeleportEntity(d) => assert_eq!(d, t),
                other => panic!("expected 65, got {:?}", other.msg_id()),
            }
        }
    }
    #[test]
    fn w4_d97_player_hurt_v2_byte_pin() {
        // `MessageBuffer.cs:3969-3989`: (byte)number, the reason block,
        // (short)damage, (byte)(direction + 1), the crit/pvp/dodgeable
        // BitsByte (`SendPlayerHurt`, `:2749-2753`), (sbyte)cooldownCounter.
        let h = PlayerHurtV2 {
            player_id: 3,
            reason: PlayerDeathReason {
                source_player_index: 5,
                source_npc_index: 40,
                source_projectile_local_index: 12,
                source_other_index: 255, // LegacyDefault's present 255
                source_projectile_type: 442,
                source_item_type: 757,
                source_item_prefix: 81,
                source_custom_reason: Some("Lava".into()),
            },
            damage: 120,
            hit_direction: -1, // rides as 0
            crit: true,
            pvp: true,
            dodgeable: true,
            cooldown_counter: -2,
        };
        // The reason block: all eight flags set (`PlayerDeathReason.cs:140-149`).
        let mut body = vec![3, 0xFF];
        body.extend_from_slice(&5i16.to_le_bytes());
        body.extend_from_slice(&40i16.to_le_bytes());
        body.extend_from_slice(&12i16.to_le_bytes());
        body.push(255); // (byte)otherIndex
        body.extend_from_slice(&442i16.to_le_bytes());
        body.extend_from_slice(&757i16.to_le_bytes());
        body.push(81); // (byte)itemPrefix
        body.push(4); // the string's 7-bit length
        body.extend_from_slice(b"Lava");
        body.extend_from_slice(&120i16.to_le_bytes());
        body.push(0); // direction -1 + 1
        body.push(0b111); // bit0 crit, bit1 pvp, bit2 dodgeable
        body.push(0xFE); // (sbyte)-2
        let f = C2s::PlayerHurtV2(h.clone()).encode();
        assert_eq!(f[2], 117);
        assert_eq!(&f[3..], &body);
        match C2s::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            C2s::PlayerHurtV2(d) => assert_eq!(d, h),
            other => panic!("expected 117, got {:?}", other.msg_id()),
        }
        let s = S2c::PlayerHurtV2(h.clone()).encode();
        assert_eq!(s[2], 117);
        assert_eq!(&s[3..], &body);
        match S2c::decode(s[2], &mut NetReader::new(&s[3..])).expect("decode") {
            S2c::PlayerHurtV2(d) => assert_eq!(d, h),
            other => panic!("expected 117, got {:?}", other.msg_id()),
        }
        // The +1 direction wraps the other way too: +1 rides as 2
        // (`MessageBuffer.cs:3976` reads it back with the -1).
        let mut h2 = h;
        h2.hit_direction = 1;
        h2.crit = false;
        h2.pvp = false;
        h2.dodgeable = false;
        let f2 = C2s::PlayerHurtV2(h2.clone()).encode();
        let dir_at = body.len() - 3; // body tail: dir, bits, sbyte
        assert_eq!(f2[3 + dir_at], 2);
        assert_eq!(f2[3 + dir_at + 1], 0);
        match C2s::decode(f2[2], &mut NetReader::new(&f2[3..])).expect("decode") {
            C2s::PlayerHurtV2(d) => assert_eq!(d, h2),
            other => panic!("expected 117, got {:?}", other.msg_id()),
        }
    }

    /// W4-g49 `56 UniqueTownNPCInfoSyncRequest` (`NetMessage.cs:1055-1063`):
    /// (short)npc; the netMode == 2 answer appends GivenName (7-bit length +
    /// UTF-8) + (int)variation. The client request is the bare slot
    /// (`NPC.cs:91798-91805`). Byte-verbatim from W4-d92.
    #[test]
    fn w4_g49_unique_town_npc_info_round_trips() {
        let req = UniqueTownNpcInfo {
            npc: 17,
            info: None,
        };
        let c = C2s::UniqueTownNpcInfo(req.clone()).encode();
        assert_eq!(c, vec![5, 0, 56, 17, 0]);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::UniqueTownNpcInfo(d) => assert_eq!(d, req),
            other => panic!("expected 56, got {:?}", other.msg_id()),
        }
        // The host answer (`MessageBuffer.cs:2694-2712` reads string + int).
        let ans = UniqueTownNpcInfo {
            npc: 17,
            info: Some(("Andrew".into(), 1)),
        };
        let f = S2c::UniqueTownNpcInfo(ans.clone()).encode();
        assert_eq!(f[2], 56);
        let mut body = Vec::new();
        body.extend_from_slice(&17i16.to_le_bytes());
        body.push(6); // Write7BitEncodedInt(6) — one byte
        body.extend_from_slice(b"Andrew");
        body.extend_from_slice(&1i32.to_le_bytes());
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::UniqueTownNpcInfo(d) => assert_eq!(d, ans),
            other => panic!("expected 56, got {:?}", other.msg_id()),
        }
        // Truncated before the variation int must not decode.
        assert!(S2c::decode(56, &mut NetReader::new(&body[..12])).is_none());
        // The bare-slot request must not decode on the S2c side (the client
        // arm always reads the string + int, `MessageBuffer.cs:2694-2712`).
        assert!(S2c::decode(56, &mut NetReader::new(&[17, 0])).is_none());
    }

    /// `NetMessage.cs:1055-1063`: `case 56: writer.Write((short)number);
    /// if (Main.netMode == 2) { writer.Write(givenName); writer.Write(variation); }`
    /// — the name/variation tail is the HOST's answer (`netMode == 2`), so a
    /// client request (`netMode == 1`) is the bare slot even when the port's
    /// shared `UniqueTownNpcInfo` carries `Some(..)` (AUDIT 18/a18-212).
    #[test]
    fn c2s_unique_town_npc_info_encode_is_the_bare_slot() {
        let req = UniqueTownNpcInfo {
            npc: 17,
            info: Some(("Andrew".into(), 1)),
        };
        let c = C2s::UniqueTownNpcInfo(req).encode();
        assert_eq!(c, vec![5, 0, 56, 17, 0]);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::UniqueTownNpcInfo(d) => {
                assert_eq!(d.npc, 17);
                assert_eq!(d.info, None);
            }
            other => panic!("expected 56, got {:?}", other.msg_id()),
        }
    }

    #[test]
    fn w4_d99_request_teleport_round_trips() {
        // `NetMessage.cs:1152-1154` (case 73), verbatim: one (byte)kind —
        // the reader's ladder 0..4 (`MessageBuffer.cs:3213-3232`:
        // potion/magic conch/demon conch/shellphone/no-space).
        for kind in 0u8..=4 {
            let q = RequestTeleport { kind };
            let f = C2s::RequestTeleport(q).encode();
            assert_eq!(f[2], 73);
            assert_eq!(&f[3..], &[kind]);
            match C2s::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
                C2s::RequestTeleport(d) => assert_eq!(d, q),
                other => panic!("expected 73, got {:?}", other.msg_id()),
            }
        }
    }

    #[test]
    fn w4_d99_angler_quest_finished_is_bodyless() {
        // No `case 75` writer arm in NetMessage.cs and the reader consumes
        // nothing (`MessageBuffer.cs:3240-3249` — it only adds the sender's
        // name on the host): the frame is exactly [len=3][75].
        let f = C2s::AnglerQuestFinished.encode();
        assert_eq!(f, vec![3, 0, 75]);
        let mut r = NetReader::new(&f[3..]);
        match C2s::decode(f[2], &mut r).expect("decode") {
            C2s::AnglerQuestFinished => {}
            other => panic!("expected 75, got {:?}", other.msg_id()),
        }
        assert_eq!(r.remaining(), 0);
    }

    /// W4-g49 `63/64 SyncTilePaintOrCoating / SyncWallPaintOrCoating`
    /// (`NetMessage.cs:1091-1097`): 63 and 64 share the case — (short)x +
    /// (short)y + (byte)paint + (byte)coat. Byte-verbatim from W4-d90.
    #[test]
    fn w4_g49_tile_and_wall_paint_round_trip() {
        let p = TilePaint {
            x: 4210,
            y: 1120,
            paint: 13,
            coat: 1,
        };
        let mut body = Vec::new();
        body.extend_from_slice(&4210i16.to_le_bytes());
        body.extend_from_slice(&1120i16.to_le_bytes());
        body.push(13);
        body.push(1);
        for (mk, sid, rid) in [
            (C2s::TilePaint as fn(TilePaint) -> C2s, 63u8, 63u8),
            (C2s::WallPaint as fn(TilePaint) -> C2s, 64, 64),
        ] {
            let c = mk(p).encode();
            assert_eq!(c[2], sid);
            assert_eq!(&c[3..], &body);
            match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
                C2s::TilePaint(d) if rid == 63 => assert_eq!(d, p),
                C2s::WallPaint(d) if rid == 64 => assert_eq!(d, p),
                other => panic!("expected {rid}, got {:?}", other.msg_id()),
            }
        }
        for (mk, sid) in [
            (S2c::TilePaint as fn(TilePaint) -> S2c, 63u8),
            (S2c::WallPaint as fn(TilePaint) -> S2c, 64),
        ] {
            let f = mk(p).encode();
            assert_eq!(f[2], sid);
            assert_eq!(&f[3..], &body);
            match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
                S2c::TilePaint(d) if sid == 63 => assert_eq!(d, p),
                S2c::WallPaint(d) if sid == 64 => assert_eq!(d, p),
                other => panic!("expected {sid}, got {:?}", other.msg_id()),
            }
        }
        // coat == 0 is the plain-paint arm (`MessageBuffer.cs:2991-2997`).
        let plain = TilePaint { coat: 0, ..p };
        let c = C2s::TilePaint(plain).encode();
        assert_eq!(*c.last().unwrap(), 0);
    }

    #[test]
    fn w4_d99_temporary_animation_round_trips() {
        // `NetMessage.cs:1167-1172` (case 77), verbatim: (short)number
        // (animationType), (ushort)number2 (tileType), (short)number3 (x),
        // (short)number4 (y) — `SendTemporaryAnimation`'s argument order
        // (`:2594`); the reader feeds Animation.NewTemporaryAnimation
        // (`MessageBuffer.cs:3269-3277`). Server→client, one addressee.
        let a = TemporaryAnimation {
            animation_type: 3,
            tile_type: 593, // the campfire toggle (`Wiring.cs:1704`)
            x: 1234,
            y: -56,
        };
        let f = S2c::TemporaryAnimation(a).encode();
        assert_eq!(f[2], 77);
        let mut body = Vec::new();
        body.extend_from_slice(&3i16.to_le_bytes());
        body.extend_from_slice(&593u16.to_le_bytes());
        body.extend_from_slice(&1234i16.to_le_bytes());
        body.extend_from_slice(&(-56i16).to_le_bytes());
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::TemporaryAnimation(d) => assert_eq!(d, a),
            other => panic!("expected 77, got {:?}", other.msg_id()),
    }
    }

    // ---- S1-I-1 wave D94: the projectile family's support ids (2nd half) ----
    // Same convention as wave A: pin the frame's id byte, the exact C# body
    // bytes (`NetMessage.cs`'s writer arms) and both decode round trips.

    #[test]
    fn w4_g49_heal_player_round_trips() {
        let h = HealPlayer {
            player_id: 2,
            heal: 37,
        };
        let f = S2c::HealPlayer(h).encode();
        assert_eq!(f[2], 66);
        let mut body = vec![2];
        body.extend_from_slice(&37i16.to_le_bytes());
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::HealPlayer(d) => assert_eq!(d, h),
            other => panic!("expected 66, got {:?}", other.msg_id()),
        }
        let c = C2s::HealPlayer(h).encode();
        assert_eq!(c[2], 66);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::HealPlayer(d) => assert_eq!(d, h),
            other => panic!("expected 66, got {:?}", other.msg_id()),
        }
    }

    #[test]
    fn w4_d99_invasion_progress_round_trips() {
        // `NetMessage.cs:1173-1178` (case 78), verbatim: (int)number
        // (progress), (int)number2 (max), (sbyte)number3 (icon),
        // (sbyte)number4 (wave). Pin the DD2 shape (icon 3, wave 5,
        // `DD2Event.cs:191`) and a negative sbyte so the sign survives.
        for p in [
            InvasionProgress {
                progress: 120,
                progress_max: 200,
                icon: 3,
                wave: 5,
            },
            InvasionProgress {
                progress: 0,
                progress_max: 1,
                icon: -1,
                wave: -2,
            },
        ] {
            let f = S2c::InvasionProgress(p).encode();
            assert_eq!(f[2], 78);
            let mut body = Vec::new();
            body.extend_from_slice(&p.progress.to_le_bytes());
            body.extend_from_slice(&p.progress_max.to_le_bytes());
            body.push(p.icon as u8);
            body.push(p.wave as u8);
            assert_eq!(&f[3..], &body);
            match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
                S2c::InvasionProgress(d) => assert_eq!(d, p),
                other => panic!("expected 78, got {:?}", other.msg_id()),
            }
        }
    }

    #[test]
    fn w4_d99_player_portal_teleport_round_trips() {
        // `NetMessage.cs:1367-1376` (case 96), verbatim field order:
        // (byte)number (player), (short)number4 (color index), number2 (x),
        // number3 (y), WriteVector2(player.velocity) — the velocity is the
        // player's live one, deliberately different from the destination
        // so a swapped pair cannot pass. Both directions
        // (`PortalHelper.cs:190` client send, `MessageBuffer.cs:3631-3651` relay).
        let p = PlayerPortalTeleport {
            player: 1,
            color_index: 4, // owner 2 * 2 + ai[1] 0 (`PortalHelper.cs:181`)
            x: 2048.5,
            y: -256.25,
            velocity_x: -2.5,
            velocity_y: -0.1, // the `ent.velocity.Y = -num * 0.1f` floor
        };
        let mut body = vec![1u8];
        body.extend_from_slice(&4i16.to_le_bytes());
        body.extend_from_slice(&2048.5f32.to_le_bytes());
        body.extend_from_slice(&(-256.25f32).to_le_bytes());
        body.extend_from_slice(&(-2.5f32).to_le_bytes());
        body.extend_from_slice(&(-0.1f32).to_le_bytes());
        let f = C2s::PlayerPortalTeleport(p).encode();
        assert_eq!(f[2], 96);
        assert_eq!(&f[3..], &body);
        match C2s::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            C2s::PlayerPortalTeleport(d) => assert_eq!(d, p),
            other => panic!("expected 96, got {:?}", other.msg_id()),
        }
        let s = S2c::PlayerPortalTeleport(p).encode();
        assert_eq!(s[2], 96);
        assert_eq!(&s[3..], &body);
        match S2c::decode(s[2], &mut NetReader::new(&s[3..])).expect("decode") {
            S2c::PlayerPortalTeleport(d) => assert_eq!(d, p),
            other => panic!("expected 96, got {:?}", other.msg_id()),
        }
    }
    #[test]
    fn s1_i_1_d94_minion_rest_target_round_trips() {
        // `NetMessage.cs:1383-1386`: (byte)number + WriteVector2 — the two
        // floats little-endian (`Player.MinionRestTargetPoint`).
        let m = MinionRestTarget {
            player_id: 5,
            x: 1234.5,
            y: -678.25,
        };
        let f = S2c::MinionRestTarget(m).encode();
        assert_eq!(f[2], 99);
        let mut body = vec![5];
        body.extend_from_slice(&1234.5f32.to_le_bytes());
        body.extend_from_slice(&(-678.25f32).to_le_bytes());
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::MinionRestTarget(d) => assert_eq!(d, m),
            other => panic!("expected 99, got {:?}", other.msg_id()),
        }
        let c = C2s::MinionRestTarget(m).encode();
        assert_eq!(c[2], 99);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::MinionRestTarget(d) => assert_eq!(d, m),
            other => panic!("expected 99, got {:?}", other.msg_id()),
        }
    }

    /// W4-g49 `68 Unknown68` (`NetMessage.cs:1124-1126`): one
    /// BinaryWriter.Write(string) — Main.clientUUID, a Guid string, so the
    /// wire is the 7-bit byte count (36 = 0x24) + the ASCII. Byte-verbatim
    /// from W4-d95.
    #[test]
    fn w4_g49_client_uuid_round_trips() {
        let uuid = "0f8fad5b-d9cb-469f-a165-70867728950e";
        let u = ClientUuid {
            uuid: uuid.to_string(),
        };
        let c = C2s::ClientUuid(u.clone()).encode();
        assert_eq!(c[2], 68);
        let mut body = vec![36];
        body.extend_from_slice(uuid.as_bytes());
        assert_eq!(&c[3..], &body);
        assert_eq!(c.len(), 3 + 1 + 36);
        let mut r = NetReader::new(&c[3..]);
        match C2s::decode(c[2], &mut r).expect("decode") {
            C2s::ClientUuid(d) => assert_eq!(d, u),
            other => panic!("expected 68, got {:?}", other.msg_id()),
        }
        assert_eq!(r.remaining(), 0);
        // The length prefix counts UTF-8 BYTES, not chars (BinaryWriter).
        let multi = ClientUuid {
            uuid: "aé☃".to_string(), // 1 + 2 + 3 = 6 bytes
        };
        let c = C2s::ClientUuid(multi.clone()).encode();
        assert_eq!(&c[3..4], &[6]);
        match C2s::decode(68, &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::ClientUuid(d) => assert_eq!(d, multi),
            other => panic!("expected 68, got {:?}", other.msg_id()),
        }
        // The empty string is a bare 0 length byte; a truncated payload
        // must not decode (`MessageBuffer.cs:3138-3140` ReadString).
        let empty = C2s::ClientUuid(ClientUuid {
            uuid: String::new(),
        })
        .encode();
        assert_eq!(&empty[3..], &[0]);
        assert!(C2s::decode(68, &mut NetReader::new(&[36, b'a'])).is_none());
    }

    #[test]
    fn w4_g49_instrument_sound_round_trips_both_directions() {
        // `NetMessage.cs:1069-1072`: (byte)number + raw float number2 (no
        // cast — the pitch rides as a full float, `Player.cs:46544`'s num6).
        let b = InstrumentSound {
            player_id: 4,
            pitch: 0.45,
        };
        let mut body = vec![4u8];
        body.extend_from_slice(&0.45f32.to_le_bytes());
        let f = C2s::InstrumentSound(b).encode();
        assert_eq!(f[2], 58);
        assert_eq!(&f[3..], &body);
        let mut r = NetReader::new(&f[3..]);
        match C2s::decode(f[2], &mut r).expect("decode") {
            C2s::InstrumentSound(d) => assert_eq!(d, b),
            other => panic!("expected 58, got {:?}", other.msg_id()),
        }
        assert_eq!(r.remaining(), 0);
        let f = S2c::InstrumentSound(b).encode();
        assert_eq!(f[2], 58);
        match S2c::decode(58, &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::InstrumentSound(d) => assert_eq!(d, b),
            other => panic!("expected 58, got {:?}", other.msg_id()),
        }
        // A negative pitch rides verbatim (the drums' num9 can be negative
        // before the round; the wire is the raw float).
        let neg = InstrumentSound {
            player_id: 0,
            pitch: -0.25,
        };
        let f = C2s::InstrumentSound(neg).encode();
        let mut body = vec![0u8];
        body.extend_from_slice(&(-0.25f32).to_le_bytes());
        assert_eq!(&f[3..], &body);
        // A truncated pitch must not decode.
        assert!(C2s::decode(58, &mut NetReader::new(&[4, 0, 0])).is_none());
    }

    #[test]
    fn s1_i_1_d94_tower_shields_round_trips() {
        // `NetMessage.cs:1401-1406`: four ushorts in the written order —
        // Solar, Vortex, Nebula, Stardust (`NPC.ShieldStrengthTower*`).
        let t = TowerShields {
            solar: 100,
            vortex: 63,
            nebula: 0,
            stardust: 42,
        };
        let f = S2c::TowerShields(t).encode();
        assert_eq!(f[2], 101);
        let mut body = Vec::new();
        for v in [100u16, 63, 0, 42] {
            body.extend_from_slice(&v.to_le_bytes());
        }
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::TowerShields(d) => assert_eq!(d, t),
            other => panic!("expected 101, got {:?}", other.msg_id()),
        }
    }

    #[test]
    fn s1_i_1_d94_poof_of_smoke_round_trips() {
        // `NetMessage.cs:1430-1432`: one uint, the HalfVector2 PackedValue.
        // 1024.0 packs to 0x6400, -2.5 to 0xc100 (sign|exp|mantissa fields).
        let packed = pack_half_vector2(1024.0, -2.5);
        assert_eq!(packed, 0x6400 | (0xc100u32 << 16));
        let p = PoofOfSmoke { packed };
        let f = S2c::PoofOfSmoke(p).encode();
        assert_eq!(f[2], 106);
        assert_eq!(&f[3..], &packed.to_le_bytes());
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::PoofOfSmoke(d) => assert_eq!(d, p),
            other => panic!("expected 106, got {:?}", other.msg_id()),
        }
        assert_eq!(unpack_half_vector2(packed), (1024.0, -2.5));
    }

    #[test]
    fn s1_i_1_d94_half_codec_pins() {
        // HalfTypeHelper.Convert both ways (FNA's verbatim tables):
        // exact powers, the round-to-nearest-even tie, subnormals, zero,
        // overflow-to-inf and NaN-keep.
        assert_eq!(half_pack(0.0), 0x0000);
        assert_eq!(half_pack(-0.0), 0x8000);
        assert_eq!(half_pack(1.0), 0x3c00);
        assert_eq!(half_pack(-2.0), 0xc000);
        assert_eq!(half_pack(0.5), 0x3800);
        assert_eq!(half_pack(65504.0), 0x7bff); // the largest finite half
        assert_eq!(half_pack(65536.0), 0x7c00); // overflow -> +inf
        assert_eq!(half_pack(f32::INFINITY), 0x7c00);
        assert_eq!(half_pack(f32::NEG_INFINITY), 0xfc00);
        assert!(half_pack(f32::NAN) & 0x7c00 == 0x7c00); // stays NaN
        assert_ne!(half_pack(f32::NAN) & 0x03ff, 0); // payload kept
        // The smallest positive subnormal: 2^-24 -> 0x0001; half of it ties
        // to even (down to 0), 1.5x of it ties up to 0x0002.
        let tiny = f32::from_bits((127 - 24) << 23); // 2^-24
        assert_eq!(half_pack(tiny), 0x0001);
        assert_eq!(half_pack(tiny * 0.5), 0x0000); // tie -> even
        assert_eq!(half_pack(tiny * 1.5), 0x0002); // tie -> even
        assert_eq!(half_pack(tiny * 0.25), 0x0000); // below half, flush
        // Round trips on every finite half bit pattern.
        for bits in 0u16..=0xffff {
            if bits & 0x7c00 == 0x7c00 {
                continue; // inf/NaN: not finite, compared by bits below
            }
            let f = half_unpack(bits);
            assert_eq!(half_pack(f), bits, "half round trip {bits:#06x}");
        }
        // Exponent 31: FNA's `HalfTypeHelper.Convert(ushort)` has no special
        // case — it computes `(((value >> 10) & 0x1f) - 15 + 127) << 23`, so
        // 31 becomes exponent 143 (2^16) with the mantissa shifted 13, i.e.
        // 0x7c00 -> 65536.0f and 0x7e00 -> 98304.0f, NOT inf/NaN. Port that
        // verbatim (Terraria writes these via `HalfVector2`).
        assert_eq!(half_unpack(0x7c00).to_bits(), 0x4780_0000); // 65536.0
        assert_eq!(half_unpack(0xfc00).to_bits(), 0xc780_0000); // -65536.0
        assert_eq!(half_unpack(0x7e00).to_bits(), 0x47c0_0000); // 98304.0
    }

    #[test]
    fn w4_d99_moonlord_countdown_round_trips() {
        // `NetMessage.cs:1413-1416` (case 103), verbatim: the raw
        // NPC.MaxMoonLordCountdown int THEN NPC.MoonLordCountdown —
        // deliberately different values so a swapped pair cannot pass;
        // the client stores them in that order (`MessageBuffer.cs:3804-3808`).
        let m = MoonlordCountdown {
            max: 600,
            countdown: 360,
        };
        let f = S2c::MoonlordCountdown(m).encode();
        assert_eq!(f[2], 103);
        let mut body = Vec::new();
        body.extend_from_slice(&600i32.to_le_bytes());
        body.extend_from_slice(&360i32.to_le_bytes());
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::MoonlordCountdown(d) => assert_eq!(d, m),
            other => panic!("expected 103, got {:?}", other.msg_id()),
        }
    }
    #[test]
    fn w4_d97_death_reason_defaults_and_legacy_default() {
        // The empty reason writes the bare 0 flag byte
        // (`PlayerDeathReason.cs:140-149` with every field at its default)
        // and reads back to the -1/0/null defaults (`:184-221`).
        let empty = PlayerDeathReason::default();
        let f = empty.write_to(NetWriter::open(id::PLAYER_HURT_V2)).finish();
        assert_eq!(&f[3..], &[0]);
        let back = PlayerDeathReason::read_from(&mut NetReader::new(&f[3..])).expect("decode");
        assert_eq!(back, empty);
        // `LegacyDefault` (`PlayerDeathReason.cs:71-77`): otherIndex 255 is
        // PRESENT (255 != -1), so bit3 sets and the byte 255 rides.
        let legacy = PlayerDeathReason {
            source_other_index: 255,
            ..Default::default()
        };
        let f = legacy.write_to(NetWriter::open(id::PLAYER_HURT_V2)).finish();
        assert_eq!(&f[3..], &[0b0000_1000, 255]);
        let back = PlayerDeathReason::read_from(&mut NetReader::new(&f[3..])).expect("decode");
        assert_eq!(back, legacy);
        // `ByNPC` (`:79-85`): only bit1 + the (short) npc slot.
        let by_npc = PlayerDeathReason {
            source_npc_index: 17,
            ..Default::default()
        };
        let f = by_npc.write_to(NetWriter::open(id::PLAYER_HURT_V2)).finish();
        let mut body = vec![0b0000_0010];
        body.extend_from_slice(&17i16.to_le_bytes());
        assert_eq!(&f[3..], &body);
        let back = PlayerDeathReason::read_from(&mut NetReader::new(&f[3..])).expect("decode");
        assert_eq!(back, by_npc);
    }

    /// W4-g49 F21-TAIL `48 LiquidUpdate` — byte-pin transplanted verbatim
    /// from W4-f21 batch 3 (`w4_f21_liquid_update_round_trips_both_directions`).
    #[test]
    fn w4_g49_liquid_update_round_trips_both_directions() {
        // `NetMessage.cs:996-1004`: (short)x + (short)y + tile.liquid byte +
        // tile.liquidType() byte (`Tile.cs:235-238`: (bTileHeader & 0x60)
        // >> 5 — 0 water / 1 lava / 2 honey / 3 shimmer).
        let b = LiquidUpdate {
            x: -12,
            y: 340,
            liquid: 255,
            liquid_type: 3, // shimmer
        };
        let mut body = (-12i16).to_le_bytes().to_vec();
        body.extend_from_slice(&340i16.to_le_bytes());
        body.push(255);
        body.push(3);
        let f = C2s::LiquidUpdate(b).encode();
        assert_eq!(f[2], 48);
        assert_eq!(&f[3..], &body);
        let mut r = NetReader::new(&f[3..]);
        match C2s::decode(f[2], &mut r).expect("decode") {
            C2s::LiquidUpdate(d) => assert_eq!(d, b),
            other => panic!("expected 48, got {:?}", other.msg_id()),
        }
        assert_eq!(r.remaining(), 0);
        let f = S2c::LiquidUpdate(b).encode();
        assert_eq!(f[2], 48);
        assert_eq!(&f[3..], &body);
        match S2c::decode(48, &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::LiquidUpdate(d) => assert_eq!(d, b),
            other => panic!("expected 48, got {:?}", other.msg_id()),
        }
        // The drained-tile shape (`MessageBuffer.cs:2514-2516` re-pushes it).
        let drained = LiquidUpdate {
            x: 5,
            y: 6,
            liquid: 0,
            liquid_type: 0,
        };
        let f = S2c::LiquidUpdate(drained).encode();
        assert_eq!(&f[3..], &[5, 0, 6, 0, 0, 0]);
        // A truncated liquidType byte must not decode.
        assert!(S2c::decode(48, &mut NetReader::new(&body[..5])).is_none());
    }

    #[test]
    fn w4_d97_player_death_v2_byte_pin() {
        // `NetMessage.cs:1477-1483`: (byte)number, the reason block,
        // (short)damage, (byte)(direction + 1), the pvp-only BitsByte
        // (`SendPlayerDeath`, `:2610-2612`) — no cooldown sbyte tail.
        let d = PlayerDeathV2 {
            player_id: 4,
            reason: PlayerDeathReason {
                source_npc_index: 17, // `ByNPC` (`PlayerDeathReason.cs:79-85`)
                ..Default::default()
            },
            damage: 999,
            hit_direction: 1, // rides as 2
            pvp: true,
        };
        let mut body = vec![4, 0b0000_0010];
        body.extend_from_slice(&17i16.to_le_bytes());
        body.extend_from_slice(&999i16.to_le_bytes());
        body.push(2); // direction 1 + 1
        body.push(0b01); // bit0 pvp (`SendPlayerDeath`, `:2611`)
        let f = C2s::PlayerDeathV2(d.clone()).encode();
        assert_eq!(f[2], 118);
        assert_eq!(&f[3..], &body);
        match C2s::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            C2s::PlayerDeathV2(got) => assert_eq!(got, d),
            other => panic!("expected 118, got {:?}", other.msg_id()),
        }
        // The host relay carries the same bytes (`MessageBuffer.cs:4004`).
        let s = S2c::PlayerDeathV2(d.clone()).encode();
        assert_eq!(s[2], 118);
        assert_eq!(&s[3..], &body);
        match S2c::decode(s[2], &mut NetReader::new(&s[3..])).expect("decode") {
            S2c::PlayerDeathV2(got) => assert_eq!(got, d),
            other => panic!("expected 118, got {:?}", other.msg_id()),
        }
        // The empty-reason PvE death: bare 0 flag byte, direction -1 rides
        // as 0, pvp bit clear (`MessageBuffer.cs:3999-4000` reads both back).
        let d2 = PlayerDeathV2 {
            player_id: 0,
            reason: PlayerDeathReason::default(),
            damage: 42,
            hit_direction: -1,
            pvp: false,
        };
        let mut body2 = vec![0, 0];
        body2.extend_from_slice(&42i16.to_le_bytes());
        body2.extend_from_slice(&[0, 0]);
        let f2 = C2s::PlayerDeathV2(d2.clone()).encode();
        assert_eq!(&f2[3..], &body2);
        match C2s::decode(f2[2], &mut NetReader::new(&f2[3..])).expect("decode") {
            C2s::PlayerDeathV2(got) => assert_eq!(got, d2),
            other => panic!("expected 118, got {:?}", other.msg_id()),
        }
    }

    #[test]
    fn w4_d99_special_fx_round_trips() {
        // `NetMessage.cs:1454-1461` (case 112), verbatim: (byte)number
        // (effect), (int)number2 (x), (int)number3 (y), (byte)number4,
        // (short)number5, (byte)number6. Kind 1 = the shaken-tree send
        // (`WorldGen.cs:63412`: height 1, passStyle, shake flag 1); kind 2
        // = fairy (`NPC.cs:48584`: number5 = type - 583). The reader tests
        // number6 == 1 (`MessageBuffer.cs:3924`).
        for f in [
            SpecialFx {
                effect: 1,
                x: 1200,
                y: 340,
                b4: 1,
                s5: 7,
                b6: 1,
            },
            SpecialFx {
                effect: 2,
                x: -64,
                y: 800,
                b4: 0,
                s5: 3, // fairyCritter type 586 - 583
                b6: 0,
            },
        ] {
            let frame = S2c::SpecialFx(f).encode();
            assert_eq!(frame[2], 112);
            let mut body = vec![f.effect];
            body.extend_from_slice(&f.x.to_le_bytes());
            body.extend_from_slice(&f.y.to_le_bytes());
            body.push(f.b4);
            body.extend_from_slice(&f.s5.to_le_bytes());
            body.push(f.b6);
            assert_eq!(&frame[3..], &body);
            match S2c::decode(frame[2], &mut NetReader::new(&frame[3..])).expect("decode") {
                S2c::SpecialFx(d) => assert_eq!(d, f),
                other => panic!("expected 112, got {:?}", other.msg_id()),
            }
        }
    }

    #[test]
    fn w4_d99_crystal_invasion_start_round_trips() {
        // `NetMessage.cs:1462-1465` (case 113), verbatim: (short)number (x)
        // + (short)number2 (y) — the SummonCrystal tile coords
        // (`DD2Event.cs:576`). Negative coords pin the sign.
        let c = CrystalInvasionStart { x: -120, y: 450 };
        let f = C2s::CrystalInvasionStart(c).encode();
        assert_eq!(f[2], 113);
        let mut body = Vec::new();
        body.extend_from_slice(&(-120i16).to_le_bytes());
        body.extend_from_slice(&450i16.to_le_bytes());
        assert_eq!(&f[3..], &body);
        match C2s::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            C2s::CrystalInvasionStart(d) => assert_eq!(d, c),
            other => panic!("expected 113, got {:?}", other.msg_id()),
        }
    }

    #[test]
    fn w4_d99_crystal_invasion_wipe_is_bodyless() {
        // No `case 114` writer arm and the reader consumes nothing
        // (`MessageBuffer.cs:3957-3962` DD2Event.WipeEntities; the send is
        // `SendData(114)` with no args, `DD2Event.cs:636`): [len=3][114].
        let f = S2c::CrystalInvasionWipe.encode();
        assert_eq!(f, vec![3, 0, 114]);
        let mut r = NetReader::new(&f[3..]);
        match S2c::decode(f[2], &mut r).expect("decode") {
            S2c::CrystalInvasionWipe => {}
            other => panic!("expected 114, got {:?}", other.msg_id()),
        }
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn w4_d99_crystal_invasion_wait_round_trips() {
        // `NetMessage.cs:1466-1468` (case 116), verbatim: the raw
        // (int)number — `_timeLeftUntilSpawningBegins`
        // (`DD2Event.cs:949`); the client stores TimeLeftBetweenWaves
        // (`MessageBuffer.cs:3966`).
        let t = CrystalInvasionWait { time_left: 1800 };
        let f = S2c::CrystalInvasionWait(t).encode();
        assert_eq!(f[2], 116);
        assert_eq!(&f[3..], &1800i32.to_le_bytes());
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::CrystalInvasionWait(d) => assert_eq!(d, t),
            other => panic!("expected 116, got {:?}", other.msg_id()),
        }
    }

    #[test]
    fn w4_d99_remove_revenge_marker_round_trips() {
        // `NetMessage.cs:1548-1550` (case 127), verbatim: the raw
        // (int)number — the marker UniqueID (`CoinLossRevengeSystem.cs:451`);
        // the client destroys it (`MessageBuffer.cs:4152-4158`). Matches
        // the 126 marker body's leading unique_id field.
        let m = RemoveRevengeMarker { unique_id: 42 };
        let f = S2c::RemoveRevengeMarker(m).encode();
        assert_eq!(f[2], 127);
        assert_eq!(&f[3..], &42i32.to_le_bytes());
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::RemoveRevengeMarker(d) => assert_eq!(d, m),
            other => panic!("expected 127, got {:?}", other.msg_id()),
        }
    }
    #[test]
    fn w4_d97_emoji_byte_pin() {
        // `NetMessage.cs:1484-1487`: (byte)number, (byte)number2 — two raw
        // bytes, no flags. 150 is the last valid emote (`EmoteID.Count` 151,
        // `UI/EmoteID.cs:317`; the gate is `MessageBuffer.cs:4016`'s host arm).
        let e = Emoji {
            player_id: 2,
            emote_id: 150,
        };
        let body = [2u8, 150];
        let f = C2s::Emoji(e).encode();
        assert_eq!(f[2], 120);
        assert_eq!(&f[3..], &body);
        match C2s::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            C2s::Emoji(got) => assert_eq!(got, e),
            other => panic!("expected 120, got {:?}", other.msg_id()),
        }
        // The C# reader consumes both bytes in every netMode
        // (`MessageBuffer.cs:4008-4022`) and only creates the bubble on the
        // host (`Main.netMode == 2`), so an S2c frame decodes as a no-op.
        match S2c::decode(120, &mut NetReader::new(&body)).expect("decode") {
            S2c::Emoji(got) => assert_eq!(got, e),
            other => panic!("expected 120, got {:?}", other.msg_id()),
        }
        assert!(S2c::decode(120, &mut NetReader::new(&[2])).is_none());
    }

    #[test]
    fn w4_d97_update_player_luck_factors_byte_pin() {
        // `NetMessage.cs:1588-1600`: (byte)number, then ladyBugLuckTimeLeft
        // (int), torchLuck (float), luckPotion (byte), HasGardenGnomeNearby
        // (bool), brokenMirrorBadLuck (bool), equipmentBasedLuckBonus
        // (float), coinLuck (float), kiteLuckLevel (byte).
        let l = UpdatePlayerLuckFactors {
            player_id: 7,
            ladybug_luck_time_left: 12345,
            torch_luck: -0.4,
            luck_potion: 2,
            has_garden_gnome_nearby: true,
            broken_mirror_bad_luck: false,
            equipment_based_luck_bonus: 0.15,
            coin_luck: 0.25,
            kite_luck_level: 3,
        };
        let mut body = vec![7];
        body.extend_from_slice(&12345i32.to_le_bytes());
        body.extend_from_slice(&(-0.4f32).to_bits().to_le_bytes());
        body.push(2); // luckPotion
        body.push(1); // HasGardenGnomeNearby
        body.push(0); // brokenMirrorBadLuck
        body.extend_from_slice(&0.15f32.to_bits().to_le_bytes());
        body.extend_from_slice(&0.25f32.to_bits().to_le_bytes());
        body.push(3); // kiteLuckLevel
        let f = C2s::UpdatePlayerLuckFactors(l).encode();
        assert_eq!(f[2], 134);
        assert_eq!(&f[3..], &body);
        match C2s::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            C2s::UpdatePlayerLuckFactors(d) => assert_eq!(d, l),
            other => panic!("expected 134, got {:?}", other.msg_id()),
        }
        // The host relay re-reads the fields off the player
        // (`MessageBuffer.cs:4297` re-sends 134) — same body bytes.
        let s = S2c::UpdatePlayerLuckFactors(l).encode();
        assert_eq!(s[2], 134);
        assert_eq!(&s[3..], &body);
        match S2c::decode(s[2], &mut NetReader::new(&s[3..])).expect("decode") {
            S2c::UpdatePlayerLuckFactors(d) => assert_eq!(d, l),
            other => panic!("expected 134, got {:?}", other.msg_id()),
    }
    }

    /// W4-g49 F21-TAIL `52 LockAndUnlock` — byte-pin transplanted from
    /// W4-f21 batch 3 (`w4_f21_lock_and_unlock_round_trips`), extended with
    /// the S2c direction the host relay (`MessageBuffer.cs:2613-2644`) needs.
    #[test]
    fn w4_g49_lock_and_unlock_round_trips_both_directions() {
        // `NetMessage.cs:1023-1027`: (byte)number2 + (short)number3 +
        // (short)number4 — the player id `number` is NOT on the wire (the
        // host relay re-sends it as 0, `MessageBuffer.cs:2623`).
        for action in [1u8, 2, 3, 0, 255] {
            let b = LockAndUnlock {
                action,
                x: -5,
                y: 1200,
            };
            let mut body = vec![action];
            body.extend_from_slice(&(-5i16).to_le_bytes());
            body.extend_from_slice(&1200i16.to_le_bytes());
            let f = C2s::LockAndUnlock(b).encode();
            assert_eq!(f[2], 52);
            assert_eq!(f.len(), 3 + 5);
            assert_eq!(&f[3..], &body);
            let mut r = NetReader::new(&f[3..]);
            match C2s::decode(f[2], &mut r).expect("decode") {
                C2s::LockAndUnlock(d) => assert_eq!(d, b),
                other => panic!("expected 52, got {:?}", other.msg_id()),
            }
            assert_eq!(r.remaining(), 0);
            // The host relay carries the same body back to the clients.
            let f = S2c::LockAndUnlock(b).encode();
            assert_eq!(f[2], 52);
            assert_eq!(&f[3..], &body);
            match S2c::decode(52, &mut NetReader::new(&f[3..])).expect("decode") {
                S2c::LockAndUnlock(d) => assert_eq!(d, b),
                other => panic!("expected 52, got {:?}", other.msg_id()),
            }
        }
        // A truncated y must not decode.
        assert!(C2s::decode(52, &mut NetReader::new(&[1, 0, 0, 0])).is_none());
    }

    /// W4-g49 F21-TAIL `44 Unknown44` / `67 Unknown67` — the reader ignore
    /// group (`MessageBuffer.cs:4643-4650`): no writer arm, no body, bare
    /// frames accepted and dropped. Transplanted from W4-f21's
    /// `w4_f21_deprecated_ignore_group_26_44_67_83_are_bare_frames` (the
    /// 26/83 twins are g48/g50's, keep-one at union).
    #[test]
    fn w4_g49_ignore_group_44_67_are_bare_frames() {
        for (msg, expect_id) in [(S2c::Unknown44, 44u8), (S2c::Unknown67, 67u8)] {
            let f = msg.encode();
            assert_eq!(f[2], expect_id);
            assert_eq!(f.len(), 3);
            let mut r = NetReader::new(&f[3..]);
            let d = S2c::decode(f[2], &mut r).expect("decode");
            assert_eq!(d.msg_id(), expect_id);
            assert_eq!(r.remaining(), 0);
        }
        // The ids are in the shared C# reader ignore group
        // (`MessageBuffer.cs:4643-4650`), so a bare C2s frame is accepted and
        // dropped on the host too.
        for (mid, want) in [(44u8, 44u8), (67, 67)] {
            let d = C2s::decode(mid, &mut NetReader::new(&[])).expect("decode");
            assert_eq!(d.msg_id(), want);
        }
    }







    #[test]
    fn w4_d97_spectate_player_byte_pin() {
        // `NetMessage.cs:1675-1678`: (byte)number, (short)number2.
        let s = SpectatePlayer {
            player_id: 255,
            target: 6,
        };
        let mut body = vec![255];
        body.extend_from_slice(&6i16.to_le_bytes());
        let f = C2s::SpectatePlayer(s).encode();
        assert_eq!(f[2], 150);
        assert_eq!(&f[3..], &body);
        match C2s::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            C2s::SpectatePlayer(d) => assert_eq!(d, s),
            other => panic!("expected 150, got {:?}", other.msg_id()),
        }
        // The stop target -1 (`MessageBuffer.cs:4483-4484` clears
        // `spectating` and relays) rides as the two's-complement short.
        let stop = SpectatePlayer {
            player_id: 3,
            target: -1,
        };
        let f = S2c::SpectatePlayer(stop).encode();
        assert_eq!(f[2], 150);
        assert_eq!(&f[3..], &[3, 0xFF, 0xFF]);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::SpectatePlayer(d) => assert_eq!(d, stop),
            other => panic!("expected 150, got {:?}", other.msg_id()),
        }
    }

    #[test]
    fn w4_d99_lucy_popup_round_trips() {
        // `NetMessage.cs:1631-1638` (case 141), verbatim: (byte)number
        // (source), (byte)number2 (variation), number3/number4 (the
        // velocity floats) THEN number5/number6 (the position ints) —
        // deliberately different magnitudes so a swapped pair cannot
        // pass. Both directions (`LucyAxeMessage.cs:133` client send,
        // `MessageBuffer.cs:4378-4380` relay).
        let l = LucyPopup {
            source: 2,
            variation: 7,
            velocity_x: 1.5,
            velocity_y: -3.25,
            x: 51200,
            y: -1024,
        };
        let mut body = vec![2u8, 7];
        body.extend_from_slice(&1.5f32.to_le_bytes());
        body.extend_from_slice(&(-3.25f32).to_le_bytes());
        body.extend_from_slice(&51200i32.to_le_bytes());
        body.extend_from_slice(&(-1024i32).to_le_bytes());
        let f = C2s::LucyPopup(l).encode();
        assert_eq!(f[2], 141);
        assert_eq!(&f[3..], &body);
        match C2s::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            C2s::LucyPopup(d) => assert_eq!(d, l),
            other => panic!("expected 141, got {:?}", other.msg_id()),
        }
        let s = S2c::LucyPopup(l).encode();
        assert_eq!(s[2], 141);
        assert_eq!(&s[3..], &body);
        match S2c::decode(s[2], &mut NetReader::new(&s[3..])).expect("decode") {
            S2c::LucyPopup(d) => assert_eq!(d, l),
            other => panic!("expected 141, got {:?}", other.msg_id()),
        }
    }

    #[test]
    fn w4_d99_crystal_invasion_skip_is_bodyless() {
        // No `case 143` writer arm and the reader consumes nothing
        // (`MessageBuffer.cs:4404-4409` AttemptToSkipWaitTime on the host;
        // the send is `SendData(143)` with no args, `DD2Event.cs:1790`):
        // [len=3][143].
        let f = C2s::CrystalInvasionSkip.encode();
        assert_eq!(f, vec![3, 0, 143]);
        let mut r = NetReader::new(&f[3..]);
        match C2s::decode(f[2], &mut r).expect("decode") {
            C2s::CrystalInvasionSkip => {}
            other => panic!("expected 143, got {:?}", other.msg_id()),
        }
        assert_eq!(r.remaining(), 0);

    }
    // ---- S1-I-1 wave B (W4-d92): the NPC family's second half ----

    #[test]
    fn s1_i_1b_fish_out_npc_round_trips() {
        // `NetMessage.cs:1558-1562`: (ushort)x, (ushort)y, (short)type —
        // TILE coordinates (the sender divides by 16, `Player.cs:52425`).
        let f = FishOutNpc {
            tile_x: 260,
            tile_y: 340,
            npc_type: 682, // the Red Slime unlock type (`MessageBuffer.cs:4198-4222`)
        };
        let c = C2s::FishOutNpc(f).encode();
        assert_eq!(c[2], 130);
        let mut body = Vec::new();
        body.extend_from_slice(&260u16.to_le_bytes());
        body.extend_from_slice(&340u16.to_le_bytes());
        body.extend_from_slice(&682i16.to_le_bytes());
        assert_eq!(&c[3..], &body);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::FishOutNpc(d) => assert_eq!(d, f),
            other => panic!("expected 130, got {:?}", other.msg_id()),
        }
        // Host-only read arm (`MessageBuffer.cs:4191` netMode == 2 gate):
        // the S2c side has no 130 body.
        assert!(S2c::decode(130, &mut NetReader::new(&body)).is_none());
        // Truncated (5 of 6 bytes) must not decode.
        assert!(C2s::decode(130, &mut NetReader::new(&body[..5])).is_none());
    }

    #[test]
    fn s1_i_1b_tamper_with_npc_round_trips() {
        // `NetMessage.cs:1563-1574`: (ushort)npc, (byte)kind; kind 1 appends
        // (int)time + (short)fromWho. The one send site is the 485
        // statue-break 582 spawn's GetImmuneTime(-1, 20)
        // (`WorldGen.cs:48373-48376`).
        let t = TamperWithNpc {
            npc: 15,
            kind: 1,
            immune: Some((-1, 20)),
        };
        let f = S2c::TamperWithNpc(t).encode();
        assert_eq!(f[2], 131);
        let mut body = Vec::new();
        body.extend_from_slice(&15u16.to_le_bytes());
        body.push(1);
        body.extend_from_slice(&(-1i32).to_le_bytes());
        body.extend_from_slice(&20i16.to_le_bytes());
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::TamperWithNpc(d) => assert_eq!(d, t),
            other => panic!("expected 131, got {:?}", other.msg_id()),
        }
        // A non-1 kind writes NO tail (`NetMessage.cs:1568` gate).
        let bare = TamperWithNpc {
            npc: 3,
            kind: 0,
            immune: None,
        };
        let g = S2c::TamperWithNpc(bare).encode();
        assert_eq!(g[2], 131);
        assert_eq!(&g[3..], &[3, 0, 0]);
        match S2c::decode(g[2], &mut NetReader::new(&g[3..])).expect("decode") {
            S2c::TamperWithNpc(d) => assert_eq!(d, bare),
            other => panic!("expected 131, got {:?}", other.msg_id()),
        }
        // A kind-1 body truncated before the fromWho must not decode.
        assert!(S2c::decode(131, &mut NetReader::new(&body[..7])).is_none());
    }

    #[test]
    fn s1_i_1b_cavern_monster_types_round_trips() {
        // `NetMessage.cs:1605-1615`: the 2×3 grid row-major, six (ushort)s
        // (`NPC.cavernMonsterType`, `NPC.cs:6585`/`:95268`); the reader
        // loops i<2 then j<3 (`MessageBuffer.cs:4316-4322`).
        let c = CavernMonsterTypes {
            types: [[494, 496, 498], [495, 497, 506]],
        };
        let f = S2c::CavernMonsterTypes(c).encode();
        assert_eq!(f[2], 136);
        assert_eq!(f.len(), 3 + 12);
        let mut body = Vec::new();
        for ty in [494u16, 496, 498, 495, 497, 506] {
            body.extend_from_slice(&ty.to_le_bytes());
        }
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::CavernMonsterTypes(d) => assert_eq!(d, c),
            other => panic!("expected 136, got {:?}", other.msg_id()),
        }
        // Five of the six shorts must not decode.
        assert!(S2c::decode(136, &mut NetReader::new(&body[..10])).is_none());
    }

    #[test]
    fn s1_i_1b_npc_buff_removal_request_round_trips() {
        // `NetMessage.cs:1616-1619`: (short)npc + (ushort)buff type; the
        // host gates the slot to 0..maxNPCs (`MessageBuffer.cs:4326`).
        let q = NpcBuffRemovalRequest {
            npc: 42,
            buff_type: 24, // Poisoned — a CanBeRemovedByNetMessage buff
        };
        let c = C2s::NpcBuffRemovalRequest(q).encode();
        assert_eq!(c[2], 137);
        let mut body = Vec::new();
        body.extend_from_slice(&42i16.to_le_bytes());
        body.extend_from_slice(&24u16.to_le_bytes());
        assert_eq!(&c[3..], &body);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::NpcBuffRemovalRequest(d) => assert_eq!(d, q),
            other => panic!("expected 137, got {:?}", other.msg_id()),
        }
        // Host-only read arm (`MessageBuffer.cs:4326` netMode == 2 gate).
        assert!(S2c::decode(137, &mut NetReader::new(&body)).is_none());
        assert!(C2s::decode(137, &mut NetReader::new(&body[..3])).is_none());
    }

    #[test]
    fn s1_i_1b_npc_debuff_damage_round_trips() {
        // `NetMessage.cs:1682-1685`: (byte)npc + (short)damage; both sides
        // apply GetHurtByDebuff, the host relays (`MessageBuffer.cs:4514-4523`).
        let d = NpcDebuffDamage { npc: 7, damage: 50 };
        let f = S2c::NpcDebuffDamage(d).encode();
        assert_eq!(f[2], 153);
        let mut body = vec![7];
        body.extend_from_slice(&50i16.to_le_bytes());
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::NpcDebuffDamage(x) => assert_eq!(x, d),
            other => panic!("expected 153, got {:?}", other.msg_id()),
        }
        // The reader consumes the body in every netMode (`MessageBuffer.cs:
        // 4514-4522`): a client-sent 153 decodes and the host applies + relays
        // it (vanilla clients never send it — `NPC.cs:93115`).
        let c = C2s::NpcDebuffDamage(d).encode();
        assert_eq!(c, f);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::NpcDebuffDamage(x) => assert_eq!(x, d),
            other => panic!("expected 153, got {:?}", other.msg_id()),
        }
        assert!(C2s::decode(153, &mut NetReader::new(&body[..2])).is_none());
        assert!(S2c::decode(153, &mut NetReader::new(&body[..2])).is_none());
    }

    #[test]
    fn s1_i_1b_unique_town_npc_info_round_trips() {
        // `NetMessage.cs:1055-1063`: (short)npc; the netMode == 2 answer
        // appends GivenName (7-bit length + UTF-8) + (int)variation. The
        // client request is the bare slot (`NPC.cs:91798-91805`).
        let req = UniqueTownNpcInfo {
            npc: 17,
            info: None,
        };
        let c = C2s::UniqueTownNpcInfo(req.clone()).encode();
        assert_eq!(c, vec![5, 0, 56, 17, 0]);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::UniqueTownNpcInfo(d) => assert_eq!(d, req),
            other => panic!("expected 56, got {:?}", other.msg_id()),
        }
        // The host answer (`MessageBuffer.cs:2694-2712` reads string + int).
        let ans = UniqueTownNpcInfo {
            npc: 17,
            info: Some(("Andrew".into(), 1)),
        };
        let f = S2c::UniqueTownNpcInfo(ans.clone()).encode();
        assert_eq!(f[2], 56);
        let mut body = Vec::new();
        body.extend_from_slice(&17i16.to_le_bytes());
        body.push(6); // Write7BitEncodedInt(6) — one byte
        body.extend_from_slice(b"Andrew");
        body.extend_from_slice(&1i32.to_le_bytes());
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::UniqueTownNpcInfo(d) => assert_eq!(d, ans),
            other => panic!("expected 56, got {:?}", other.msg_id()),
        }
        // Truncated before the variation int must not decode.
        assert!(S2c::decode(56, &mut NetReader::new(&body[..12])).is_none());
        // The bare-slot request must not decode on the S2c side (the client
        // arm always reads the string + int, `MessageBuffer.cs:2694-2712`).
        assert!(S2c::decode(56, &mut NetReader::new(&[17, 0])).is_none());
    }

    #[test]
    fn s1_i_1b_npc_extra_value_round_trips() {
        // `NetMessage.cs:1351-1356`: (short)npc, (int)value, float x, y —
        // number3/number4 are floats (WorldItem.cs:1193 passes position.X/Y;
        // the reader ReadSingles them, `MessageBuffer.cs:3535-3540`).
        let e = NpcExtraValue {
            npc: 5,
            value: 1250, // a delta on the C2s leg, the total on the S2c leg
            x: 4096.5,
            y: 1024.25,
        };
        let mut body = Vec::new();
        body.extend_from_slice(&5i16.to_le_bytes());
        body.extend_from_slice(&1250i32.to_le_bytes());
        body.extend_from_slice(&4096.5f32.to_bits().to_le_bytes());
        body.extend_from_slice(&1024.25f32.to_bits().to_le_bytes());
        // The client's coin-credit delta (`WorldItem.cs:1193`).
        let c = C2s::NpcExtraValue(e).encode();
        assert_eq!(c[2], 92);
        assert_eq!(c.len(), 3 + 14);
        assert_eq!(&c[3..], &body);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::NpcExtraValue(d) => assert_eq!(d, e),
            other => panic!("expected 92, got {:?}", other.msg_id()),
        }
        // The host's relay of the accumulated total
        // (`MessageBuffer.cs:3551`).
        let f = S2c::NpcExtraValue(e).encode();
        assert_eq!(f[2], 92);
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::NpcExtraValue(d) => assert_eq!(d, e),
            other => panic!("expected 92, got {:?}", other.msg_id()),
        }
        // Truncated before the y float must not decode.
        assert!(C2s::decode(92, &mut NetReader::new(&body[..10])).is_none());
        assert!(S2c::decode(92, &mut NetReader::new(&body[..13])).is_none());
    }

    #[test]
    fn s1_i_1b_npc_strike_ack_is_bodyless() {
        // `SendData` has no case 162 — the frame is the bare id
        // (`MessageBuffer.cs:1768-1771` sends it at the head of the 28 arm;
        // `:1819-1824` the client pops NPC.pendingDamages[0]).
        let f = S2c::NpcStrikeAck.encode();
        assert_eq!(f, vec![3, 0, 162]);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::NpcStrikeAck => {}
            other => panic!("expected 162, got {:?}", other.msg_id()),
        }
        assert!(C2s::decode(162, &mut NetReader::new(&[])).is_none());
    }
    /// W4-g52 — `162 DamageNPCAck` (`MessageID.cs:338`): NO body, `SendData`
    /// has no case 162, so the frame is the bare id (`MessageBuffer.cs:
    /// 1768-1771` sends it at the head of the `28` arm; `:1819-1824` the
    /// client pops `NPC.pendingDamages[0]`). Byte-verbatim with the d92 codec.
    #[test]
    fn w4_g52_npc_strike_ack_is_bodyless() {
        let f = S2c::NpcStrikeAck.encode();
        assert_eq!(f, vec![3, 0, 162]);
        assert_eq!(S2c::NpcStrikeAck.msg_id(), id::NPC_STRIKE_ACK);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::NpcStrikeAck => {}
            other => panic!("expected 162, got {:?}", other.msg_id()),
        }
        // The client never sends it — no C2s arm exists.
        assert!(C2s::decode(162, &mut NetReader::new(&[])).is_none());
    }

    // ---- S1-I-1 wave B (W4-d89): the 1-16 region census ----

    #[test]
    fn s1_i_1b_tile_frame_section_round_trips() {
        // `NetMessage.cs:427-432`: four (short)s — startX, startY,
        // endXInclusive, endYInclusive (`MessageBuffer.cs:942-947` reads
        // them into `WorldGen.SectionTileFrame`).
        let t = TileFrameSection {
            start_x: 3,
            start_y: -2,
            end_x: 7,
            end_y: 5,
        };
        let f = S2c::TileFrameSection(t).encode();
        assert_eq!(f[2], 11);
        let mut body = Vec::new();
        for v in [3i16, -2, 7, 5] {
            body.extend_from_slice(&v.to_le_bytes());
        }
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::TileFrameSection(d) => assert_eq!(d, t),
            other => panic!("expected 11, got {:?}", other.msg_id()),
        }
        // A truncated body (3 of 4 shorts) is malformed, not a partial frame.
        assert!(S2c::decode(11, &mut NetReader::new(&body[..6])).is_none());
    }

    #[test]
    fn s1_i_1b_unknown_15_is_a_bare_no_op_frame() {
        // `MessageID.cs:38-39` ([Old]); no writer arm; the reader's ignore
        // group (`MessageBuffer.cs:4483-4490`) consumes nothing.
        let f = S2c::Unknown15.encode();
        assert_eq!(f[2], 15);
        assert_eq!(f.len(), 3, "id 15 has no body");
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::Unknown15 => {}
            other => panic!("expected 15, got {:?}", other.msg_id()),
        }
    }

    // ---- S1-I-1 wave B: per-id round trips for the world-sync region ----
    // Same convention as wave A: pin the id byte, the exact C# body bytes
    // (`NetMessage.cs`'s writer arms) and the decode round trip.

    #[test]
    fn s1_i_1b_tile_edit_round_trips() {
        // `NetMessage.cs:524-530`: (byte)kind + (short)x + (short)y +
        // (short)value + (byte)style.
        let t = TileEdit {
            kind: 1,
            x: 4180,
            y: 1130,
            value: 30,
            style: 2,
        };
        let f = S2c::TileEdit(t).encode();
        assert_eq!(f[2], 17);
        let mut body = vec![1];
        body.extend_from_slice(&4180i16.to_le_bytes());
        body.extend_from_slice(&1130i16.to_le_bytes());
        body.extend_from_slice(&30i16.to_le_bytes());
        body.push(2);
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::TileEdit(d) => assert_eq!(d, t),
            other => panic!("expected 17, got {:?}", other.msg_id()),
        }
        let c = C2s::TileEdit(t).encode();
        assert_eq!(c[2], 17);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::TileEdit(d) => assert_eq!(d, t),
            other => panic!("expected 17, got {:?}", other.msg_id()),
        }
        // Kind 0 (KillTile) with the fail flag riding `value` = 1
        // (`DelegateMethods.cs:571`'s `1f` → the host relay's num152).
        let kill = TileEdit { kind: 0, x: -3, y: 0, value: 1, style: 0 };
        let k = C2s::TileEdit(kill).encode();
        match C2s::decode(k[2], &mut NetReader::new(&k[3..])).expect("decode") {
            C2s::TileEdit(d) => assert_eq!(d, kill),
            other => panic!("expected 17, got {:?}", other.msg_id()),
        }
        // A truncated body (4 of 8 bytes) must not decode.
        assert!(C2s::decode(17, &mut NetReader::new(&body[..4])).is_none());
    }

    #[test]
    fn s1_i_1b_tile_frame_section_world_sync_witness() {
        // `NetMessage.cs:427-432`: four shorts; the reader feeds
        // `WorldGen.SectionTileFrame(startX, startY, endXInclusive,
        // endYInclusive)` (`MessageBuffer.cs:898`, `WorldGen.cs:80343`).
        let f = TileFrameSection {
            start_x: 200,
            start_y: 150,
            end_x: 399,
            end_y: 299,
        };
        let frame = S2c::TileFrameSection(f).encode();
        assert_eq!(frame[2], 11);
        let mut body = Vec::new();
        for v in [200i16, 150, 399, 299] {
            body.extend_from_slice(&v.to_le_bytes());
        }
        assert_eq!(&frame[3..], &body);
        match S2c::decode(frame[2], &mut NetReader::new(&frame[3..])).expect("decode") {
            S2c::TileFrameSection(d) => assert_eq!(d, f),
            other => panic!("expected 11, got {:?}", other.msg_id()),
        }
        // Read-side only (deprecated, 0 SendData sites) — no C2s codec.
        assert!(C2s::decode(11, &mut NetReader::new(&body)).is_none());
    }

    #[test]
    fn s1_i_1b_door_toggle_round_trips() {
        // `NetMessage.cs:537-542`: (byte)action + (short)x + (short)y +
        // ((number4 == 1f) ? 1 : 0).
        let d = DoorToggle {
            action: 0,
            x: 4200,
            y: 1100,
            direction: 1,
        };
        let f = S2c::DoorToggle(d).encode();
        assert_eq!(f[2], 19);
        let mut body = vec![0];
        body.extend_from_slice(&4200i16.to_le_bytes());
        body.extend_from_slice(&1100i16.to_le_bytes());
        body.push(1);
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::DoorToggle(dd) => assert_eq!(dd, d),
            other => panic!("expected 19, got {:?}", other.msg_id()),
        }
        let c = C2s::DoorToggle(d).encode();
        assert_eq!(c[2], 19);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::DoorToggle(dd) => assert_eq!(dd, d),
            other => panic!("expected 19, got {:?}", other.msg_id()),
        }
        // The tall-gate close (action 5) rides direction 0 — the reader
        // maps `!= 0` to 1 else -1 (`MessageBuffer.cs:1306`).
        let gate = DoorToggle { action: 5, x: 10, y: 20, direction: 0 };
        let g = C2s::DoorToggle(gate).encode();
        assert_eq!(g[3], 5);
        assert_eq!(*g.last().unwrap(), 0);
        // The C# writer always emits the 4th byte (`NetMessage.cs:543-548`),
        // so a real sender's frame round-trips even with an out-of-world
        // tile; the C# reader's `InWorld` gate (`MessageBuffer.cs:1356-1358`)
        // only skips consuming the byte there (AUDIT 18/a18-213).
        let far = DoorToggle {
            action: 0,
            x: i16::MAX,
            y: i16::MIN,
            direction: 1,
        };
        let ff = C2s::DoorToggle(far).encode();
        assert!(
            matches!(
                C2s::decode(ff[2], &mut NetReader::new(&ff[3..])),
                Some(C2s::DoorToggle(d)) if d == far
            ),
            "the writer's unconditional 4th byte round-trips"
        );
    }

    #[test]
    fn s1_i_1b_tile_and_wall_paint_round_trip() {
        // `NetMessage.cs:1081-1087` — 63 and 64 share the case: (short)x +
        // (short)y + (byte)paint + (byte)coat.
        let p = TilePaint {
            x: 4210,
            y: 1120,
            paint: 13,
            coat: 1,
        };
        let mut body = Vec::new();
        body.extend_from_slice(&4210i16.to_le_bytes());
        body.extend_from_slice(&1120i16.to_le_bytes());
        body.push(13);
        body.push(1);
        for (mk, sid, rid) in [
            (C2s::TilePaint as fn(TilePaint) -> C2s, 63u8, 63u8),
            (C2s::WallPaint as fn(TilePaint) -> C2s, 64, 64),
        ] {
            let c = mk(p).encode();
            assert_eq!(c[2], sid);
            assert_eq!(&c[3..], &body);
            match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
                C2s::TilePaint(d) if rid == 63 => assert_eq!(d, p),
                C2s::WallPaint(d) if rid == 64 => assert_eq!(d, p),
                other => panic!("expected {rid}, got {:?}", other.msg_id()),
            }
        }
        for (mk, sid) in [
            (S2c::TilePaint as fn(TilePaint) -> S2c, 63u8),
            (S2c::WallPaint as fn(TilePaint) -> S2c, 64),
        ] {
            let f = mk(p).encode();
            assert_eq!(f[2], sid);
            assert_eq!(&f[3..], &body);
            match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
                S2c::TilePaint(d) if sid == 63 => assert_eq!(d, p),
                S2c::WallPaint(d) if sid == 64 => assert_eq!(d, p),
                other => panic!("expected {sid}, got {:?}", other.msg_id()),
            }
        }
        // coat == 0 is the plain-paint arm (`MessageBuffer.cs:2991-2997`).
        let plain = TilePaint { coat: 0, ..p };
        let c = C2s::TilePaint(plain).encode();
        assert_eq!(*c.last().unwrap(), 0);
    }


    // ---- S1-I-1 projectile-family first half (W4-d93): 27/28/29/95 ----

    #[test]
    fn s1_i_1d93_sync_projectile_body_bytes() {
        // `NetMessage.cs:776-842` (case 27), verbatim field order: key int,
        // Vector2 position, Vector2 velocity, (short)type, flags1 BitsByte,
        // [flags2 BitsByte when flags1 bit 2], ai[0], ai[1], (ushort)banner,
        // (short)damage, float knockBack, (short)originalDamage, ai[2].
        let st = ProjectileState {
            key: projectile_key(1, 2, 0),
            x: 16.0,
            y: -32.5,
            vx: 1.5,
            vy: -2.0,
            kind: 4,
            ai0: Some(0.25),
            ai1: None,
            banner_id: 0,
            damage: 12,
            knock_back: 3.0,
            original_damage: 0,
            ai2: Some(-1.0),
            update_active_only: false,
            force_new: false,
        };
        let f = st.frame();
        assert_eq!(f[2], 27);
        let mut body = Vec::new();
        body.extend_from_slice(&st.key.to_le_bytes());
        for v in [16.0f32, -32.5, 1.5, -2.0] {
            body.extend_from_slice(&v.to_le_bytes());
        }
        body.extend_from_slice(&4i16.to_le_bytes());
        // bits: 0 ai0, 2 flags2-present, 4 damage, 5 knockback.
        body.push(0x35);
        body.push(0x01); // flags2: bit 0 = ai[2] present
        body.extend_from_slice(&0.25f32.to_le_bytes());
        body.extend_from_slice(&12i16.to_le_bytes());
        body.extend_from_slice(&3.0f32.to_le_bytes());
        body.extend_from_slice(&(-1.0f32).to_le_bytes());
        assert_eq!(&f[3..], &body);
        let back = C2s::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode");
        assert_eq!(back.encode(), f);
        // The minimal body (`MessageBuffer.cs:1715-1724` with every
        // conditional absent): flags1 = 0 writes NO flags2 byte and no
        // extras — 23 bytes of body.
        let bare = ProjectileState {
            key: 513,
            x: 0.0,
            y: 0.0,
            vx: 0.0,
            vy: 0.0,
            kind: 1,
            ai0: None,
            ai1: None,
            banner_id: 0,
            damage: 0,
            knock_back: 0.0,
            original_damage: 0,
            ai2: None,
            update_active_only: false,
            force_new: false,
        };
        let b = bare.frame();
        assert_eq!(b[2], 27);
        assert_eq!(b.len(), 3 + 4 + 16 + 2 + 1);
        assert_eq!(b[3 + 4 + 16 + 2], 0); // flags1 = 0, no flags2 follows
        assert_eq!(
            C2s::decode(b[2], &mut NetReader::new(&b[3..]))
                .expect("decode")
                .encode(),
            b
        );
    }

    #[test]
    fn s1_i_1d93_kill_projectile_body_bytes() {
        // `NetMessage.cs:852-855` (case 29): `number` (the key int) +
        // `Vector2(number2, number3)`. Both directions carry the position
        // verbatim — the C2s used to hardcode NaN, which dropped the kill
        // site's entry snapshot (`Projectile.cs:77256`).
        let key = projectile_key(2, 7, 1);
        let mut body = Vec::new();
        body.extend_from_slice(&key.to_le_bytes());
        body.extend_from_slice(&12.5f32.to_le_bytes());
        body.extend_from_slice(&(-8.0f32).to_le_bytes());
        let c = C2s::ProjectileDead {
            key,
            x: 12.5,
            y: -8.0,
        }
        .encode();
        assert_eq!(c[2], 29);
        assert_eq!(&c[3..], &body);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::ProjectileDead { key: k, x, y } => {
                assert_eq!((k, x, y), (key, 12.5, -8.0));
            }
            other => panic!("expected 29, got {:?}", other.msg_id()),
        }
        let s = S2c::ProjectileDead {
            key,
            x: 12.5,
            y: -8.0,
        }
        .encode();
        assert_eq!(s[2], 29);
        assert_eq!(&s[3..], &body);
        // The NaN/NaN silent-deactivate variant (`Projectile.cs:16697`)
        // survives the wire bit-for-bit (`MessageBuffer.cs:1835-1843`).
        let nan = C2s::ProjectileDead {
            key,
            x: f32::NAN,
            y: f32::NAN,
        }
        .encode();
        match C2s::decode(nan[2], &mut NetReader::new(&nan[3..])).expect("decode") {
            C2s::ProjectileDead { x, y, .. } => {
                assert!(x.is_nan() && y.is_nan());
            }
            other => panic!("expected 29, got {:?}", other.msg_id()),
        }
    }

    /// W4-g52 — `34 ChestUpdates` (`NetMessage.cs:913-927`): byte action +
    /// three shorts + the fifth short — the host writes `number5`, the client
    /// a literal 0 (`:926`); the host reader zeroes it
    /// (`MessageBuffer.cs:1991-1994`), the client keeps it (`:1990`).
    /// Byte-verbatim with the g48 codec (keep-one at merge).
    #[test]
    fn w4_g52_chest_updates_round_trips() {
        let u = ChestUpdates {
            action: 0,
            x: 120,
            y: 340,
            style: 4,
            chest: 17,
        };
        let f = S2c::ChestUpdates(u).encode();
        assert_eq!(f[2], 34);
        let mut body = vec![0];
        for v in [120i16, 340, 4, 17] {
            body.extend_from_slice(&v.to_le_bytes());
        }
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::ChestUpdates(d) => assert_eq!(d, u),
            other => panic!("expected 34, got {:?}", other.msg_id()),
        }
        // The client's destroy ask (`Player.cs:53787`): action 1, style and
        // index default to 0 — the writer's else branch (`:924-927`).
        let c = C2s::ChestUpdates(ChestUpdates {
            action: 1,
            x: 120,
            y: 340,
            style: 0,
            chest: 17, // ignored on the wire: the client writes 0
        })
        .encode();
        assert_eq!(c[2], 34);
        assert_eq!(&c[c.len() - 2..], &0i16.to_le_bytes());
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::ChestUpdates(d) => {
                assert_eq!(d.action, 1);
                assert_eq!((d.x, d.y, d.style, d.chest), (120, 340, 0, 0));
            }
            other => panic!("expected 34, got {:?}", other.msg_id()),
        }
        // The refusal relay: chest = -1 (`MessageBuffer.cs:2006`).
        let refused = ChestUpdates { chest: -1, ..u };
        let f = S2c::ChestUpdates(refused).encode();
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::ChestUpdates(d) => assert_eq!(d.chest, -1),
            other => panic!("expected 34, got {:?}", other.msg_id()),
        }
    }

    // ---- W4-g52: the SendData relay arms (NetMessage.cs:1692-1826) ----

    /// A live server with `n` raw-socket peers (no handshake — the relay
    /// tests drive the slot state directly and read the pushed frames).
    fn relay_server_with_peers(n: usize) -> (Server, Vec<TcpStream>) {
        let server = Server::start(0, String::new()).unwrap();
        let addr = server.addr().to_string();
        let mut socks = Vec::new();
        for _ in 0..n {
            socks.push(TcpStream::connect(&addr).unwrap());
        }
        let deadline = Instant::now() + std::time::Duration::from_secs(5);
        while server.client_count() < n && Instant::now() < deadline {
            thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(server.client_count(), n, "the accept thread registered all");
        (server, socks)
    }

    /// Drains everything queued on a peer socket; returns the frame ids.
    fn drained_ids(sock: &mut TcpStream) -> Vec<u8> {
        sock.set_read_timeout(Some(std::time::Duration::from_millis(150)))
            .unwrap();
        let mut ids = Vec::new();
        // A timeout is an `Err`; a malformed length is an `Err` too.
        while let Ok(f) = read_frame(sock) {
            ids.push(f[0]);
        }
        ids
    }

    fn empty_tile_block() -> S2c {
        S2c::TileBlock(Box::new(TileBlock {
            x: 0,
            y: 0,
            w: 1,
            h: 1,
            records: vec![TileRecord {
                active: false,
                kind: 0,
                frame_important: false,
                frame_x: 0,
                frame_y: 0,
                wall: 0,
                wall_frame: 0,
                liquid: 0,
                liquid_kind: 0,
                half_brick: false,
                slope: 0,
                actuator: false,
                inactive: false,
                paint: 0,
                wall_paint: 0,
                paint_set: false,
                wall_paint_set: false,
                liquid_set: false,
                wires: 0,
                invisible_block: false,
                invisible_wall: false,
                fullbright_block: false,
                fullbright_wall: false,
            }],
            chests: Vec::new(),
            signs: Vec::new(),
            tile_entities: Vec::new(),
        }))
    }

    fn one_tile_square(x: i16, y: i16, w: u8, h: u8) -> S2c {
        let mut r = match empty_tile_block() {
            S2c::TileBlock(b) => b.records[0],
            _ => unreachable!(),
        };
        r.active = true;
        r.kind = 1;
        S2c::SectionRange(Box::new(SectionRange {
            x,
            y,
            w,
            h,
            change_type: 0,
            records: vec![r; (w as usize) * (h as usize)],
        }))
    }
    #[test]
    fn s1_i_1b_the_1_to_16_region_is_fully_mapped() {
        // The census against `MessageID.cs:9-41`: every id 1..=16 has a
        // constant in `id` (11/15 landed with wave B). 17-19 stay outside
        // this family (17 superseded by 20, 18 rides internal 205).
        let region: [u8; 16] = [
            id::CONNECT,
            id::DISCONNECT,
            id::PLAYER_ID,
            id::PLAYER_INFO,
            id::PLAYER_INVENTORY,
            id::WORLD_REQUEST,
            id::WORLD_INFO,
            id::SPAWN_REQUEST,
            id::STATUS,
            id::TILE_BLOCK,
            id::TILE_FRAME_SECTION,
            id::PLAYER_SPAWN,
            id::PLAYER_STATE,
            id::PLAYER_ACTIVE,
            id::UNKNOWN_15,
            id::PLAYER_HP,
        ];
        for (i, v) in region.iter().enumerate() {
            assert_eq!(*v as usize, i + 1, "MessageID region slot {}", i + 1);
        }
    }

    #[test]
    fn s1_i_1b_team_change_from_ui_shares_the_45_body() {
        // `NetMessage.cs:970-974` — 157 shares 45's writer case: (byte)player
        // + (byte)team. The reader tail (`MessageBuffer.cs:2355-2363`) is the
        // dispatcher's job (S1-I-4).
        let t = TeamChange { player_id: 3, team: 2 };
        let c = C2s::TeamChangeFromUi(t).encode();
        assert_eq!(c[2], 157);
        assert_eq!(&c[3..], &[3, 2]);
        // Byte-identical body to the 45 codec, only the id byte differs.
        let plain = C2s::TeamChange(t).encode();
        assert_eq!(&c[3..], &plain[3..]);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::TeamChangeFromUi(d) => assert_eq!(d, t),
            other => panic!("expected 157, got {:?}", other.msg_id()),
        }
    }

    #[test]
    fn s1_i_1d93_damage_npc_body_bytes() {
        // `NetMessage.cs:844-850` (case 28): (byte)npc, (byte)generation,
        // (short)damage, float knockback, (byte)(hitDirection + 1),
        // (byte)crit. The NPC-family apply arms belong to the NPC half
        // (W4-d91/d92); this pins the shared wire layout only.
        let st = NpcStrike {
            npc: 7,
            generation: 2,
            damage: -13,
            knock_back: 5.5,
            hit_direction: -1,
            crit: true,
        };
        let c = C2s::NpcStrike(st).encode();
        assert_eq!(c[2], 28);
        let mut body = vec![7, 2];
        body.extend_from_slice(&(-13i16).to_le_bytes());
        body.extend_from_slice(&5.5f32.to_le_bytes());
        body.push(0); // (-1 + 1f) as byte — the wire offset (`:849`)
        body.push(1);
        assert_eq!(&c[3..], &body);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::NpcStrike(d) => assert_eq!(d, st),
            other => panic!("expected 28, got {:?}", other.msg_id()),
        }
        let s = S2c::NpcStrike(st).encode();
        assert_eq!(s[2], 28);
        assert_eq!(&s[3..], &body);
        match S2c::decode(s[2], &mut NetReader::new(&s[3..])).expect("decode") {
            S2c::NpcStrike(d) => assert_eq!(d, st),
            other => panic!("expected 28, got {:?}", other.msg_id()),
        }
    }

    #[test]
    fn s1_i_1b_extra_spawn_loaded_round_trips() {
        // `NetMessage.cs:1659-1661`: one (byte)player; the reader spawns with
        // `PlayerSpawnContext.TeamSwap` = 3 (`MessageBuffer.cs:4453-4454`,
        // `PlayerSpawnContext.cs:5-8`).
        let f = S2c::ExtraSpawnLoaded { player_id: 4 }.encode();
        assert_eq!(f[2], 158);
        assert_eq!(&f[3..], &[4]);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::ExtraSpawnLoaded { player_id } => assert_eq!(player_id, 4),
            other => panic!("expected 158, got {:?}", other.msg_id()),
        }
        // Read-side only — the C# sends it from the server's 157 tail.
        assert!(C2s::decode(158, &mut NetReader::new(&[4])).is_none());
    }

    /// The default arm (`NetMessage.cs:1801-1811`): the `broadcast` flag
    /// opens at State 10 (`MessageBuffer.cs:928`), the State >= 3 bypass is
    /// `10 TileBlock` ONLY, and `ignoreClient` drops the sender.
    #[test]
    fn w4_g52_default_arm_gates_on_broadcast_with_the_tile_block_bypass() {
        let (server, mut socks) = relay_server_with_peers(2);
        // Both FRESH: nothing fans out.
        server.broadcast(&S2c::Ping);
        assert!(drained_ids(&mut socks[0]).is_empty());
        assert!(drained_ids(&mut socks[1]).is_empty());
        // Slot 1 in-world, slot 2 still streaming (State 3).
        server.set_state(1, slot_state::IN_WORLD);
        server.set_state(2, slot_state::SPAWN_REQUESTED);
        server.broadcast(&S2c::Ping);
        assert_eq!(drained_ids(&mut socks[0]), vec![id::PING]);
        assert!(
            drained_ids(&mut socks[1]).is_empty(),
            "State 3 has no broadcast flag — the bypass is id 10 only"
        );
        server.broadcast(&empty_tile_block());
        assert_eq!(drained_ids(&mut socks[0]), vec![id::TILE_BLOCK]);
        assert_eq!(
            drained_ids(&mut socks[1]),
            vec![id::TILE_BLOCK],
            "`(State >= 3 && msgType == 10)` streams sections pre-join"
        );
        // ignoreClient = 1: the sender never gets its own relay.
        server.broadcast_except(&S2c::Ping, 1);
        assert!(drained_ids(&mut socks[0]).is_empty());
        assert!(drained_ids(&mut socks[1]).is_empty());
        server.set_state(2, slot_state::IN_WORLD);
        server.broadcast_except(&S2c::Ping, 1);
        assert!(drained_ids(&mut socks[0]).is_empty());
        assert_eq!(drained_ids(&mut socks[1]), vec![id::PING]);
    }
    #[test]
    fn s1_i_1b_section_request_round_trips() {
        // `NetMessage.cs:1662-1665` writes two (short)s; the reader reads two
        // ReadUInt16 (`MessageBuffer.cs:4460`) — the non-negative section
        // indices are the same bytes either way.
        let c = C2s::SectionRequest { section_x: 21, section_y: 7 }.encode();
        assert_eq!(c[2], 159);
        let mut body = Vec::new();
        body.extend_from_slice(&21u16.to_le_bytes());
        body.extend_from_slice(&7u16.to_le_bytes());
        assert_eq!(&c[3..], &body);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::SectionRequest { section_x, section_y } => {
                assert_eq!((section_x, section_y), (21, 7));
            }
            other => panic!("expected 159, got {:?}", other.msg_id()),
        }
        // The section math the request keys on: `Netplay.GetSectionX/Y`
        // (`Netplay.cs:770-777`) = the port's `section_x/y` — a spawn at
        // tile (4200, 1100) asks for section (21, 7).
        assert_eq!(section_x(4200), 21);
        assert_eq!(section_y(1100), 7);
        // Truncated body must not decode.
        assert!(C2s::decode(159, &mut NetReader::new(&body[..3])).is_none());
    }

    /// The `20` arm (`NetMessage.cs:1708-1718`): the square's four corners
    /// (`RemoteClient.SectionRange`, `RemoteClient.cs:191-218`) must land in
    /// a section the slot already holds — the LATCH, not the check-time grid
    /// — and there is no State-3 bypass on this arm.
    #[test]
    fn w4_g52_tile_square_relays_only_to_slots_holding_a_corner_section() {
        let (server, mut socks) = relay_server_with_peers(3);
        for i in 1..=2 {
            server.set_state(i, slot_state::IN_WORLD);
            server.ensure_sections(i, 900, 600); // 4x4 floor grid (stream_sections_x/y)
        }
        // Slot 3 never reaches State 10 — its broadcast flag stays closed
        // (the C# State never lowers; `Reset` clears on reuse only).
        server.set_state(3, slot_state::SPAWN_REQUESTED);
        server.ensure_sections(3, 900, 600);
        server.mark_section_sent(1, 0, 0);
        server.mark_section_sent(2, 2, 1);
        server.mark_section_sent(3, 0, 0); // latched, but no broadcast flag
        // A check-time stamp alone does NOT satisfy the 20 arm.
        server.mark_section_checked(2, 0, 0, 1000);
        // 1x1 at (10,10): every corner in section (0,0) — slot 1 only.
        server.relay_tile_square(&one_tile_square(10, 10, 1, 1), None);
        assert_eq!(drained_ids(&mut socks[0]), vec![id::SECTION_RANGE]);
        assert!(drained_ids(&mut socks[1]).is_empty());
        assert!(
            drained_ids(&mut socks[2]).is_empty(),
            "the 20 arm has no State-3 bypass (NetMessage.cs:1712)"
        );
        // 3x3 at (198,148): corners (0,0)/(1,0)/(0,1)/(1,1) — slot 1 holds
        // (0,0); slot 2's (2,1) is not a corner.
        server.relay_tile_square(&one_tile_square(198, 148, 3, 3), None);
        assert_eq!(drained_ids(&mut socks[0]), vec![id::SECTION_RANGE]);
        assert!(drained_ids(&mut socks[1]).is_empty());
        // 1x1 at (410,160): section (2,1) — slot 2 only.
        server.relay_tile_square(&one_tile_square(410, 160, 1, 1), None);
        assert!(drained_ids(&mut socks[0]).is_empty());
        assert_eq!(drained_ids(&mut socks[1]), vec![id::SECTION_RANGE]);
        // In-grid but unheld: (650,450) is section (3,3) of the 4x4 grid —
        // nobody holds it, so the square reaches no one.
        server.relay_tile_square(&one_tile_square(650, 450, 1, 1), None);
        assert!(drained_ids(&mut socks[0]).is_empty());
        assert!(drained_ids(&mut socks[1]).is_empty());
        // Out-of-grid probe: (850,550) is section (4,3), past the port's
        // 4-wide latch grid, so the bounds guard skips it (the C# array
        // carries an extra +1 slack column/row, `RemoteClient.cs:35`; the
        // port's stream grid is the floor count, R-L7-9).
        server.relay_tile_square(&one_tile_square(850, 550, 1, 1), None);
        assert!(drained_ids(&mut socks[0]).is_empty());
        assert!(drained_ids(&mut socks[1]).is_empty());
        // The size is max(w, h) (`:1712`): a 1x3 at (199,0) reaches section
        // (1,0) with its far corner — slot 1's (0,0) is the first corner.
        server.relay_tile_square(&one_tile_square(199, 0, 1, 3), None);
        assert_eq!(drained_ids(&mut socks[0]), vec![id::SECTION_RANGE]);
        assert!(drained_ids(&mut socks[1]).is_empty());
    }
    #[test]
    fn s1_i_1d93_murder_portal_round_trips() {
        // `NetMessage.cs:1333-1336` (case 95): (ushort)number (the peer's
        // owner id) + (byte)number2 (the portal form, ai[1]). Client→server
        // only — the C# host never sends 95 (`MessageBuffer.cs:3519-3537`
        // reads it at netMode == 2 only).
        let c = C2s::MurderPortal { owner: 3, form: 1 }.encode();
        assert_eq!(c[2], 95);
        assert_eq!(&c[3..], &[3, 0, 1]);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::MurderPortal { owner, form } => assert_eq!((owner, form), (3, 1)),
            other => panic!("expected 95, got {:?}", other.msg_id()),
        }
        // No S2c counterpart exists in the C# reader.
        assert!(S2c::decode(95, &mut NetReader::new(&[3, 0, 1])).is_none());
    }

    #[test]
    fn s1_i_1d93_golf_ball_in_cup_body_bytes() {
        // `NetMessage.cs:1521-1527` (case 128): (byte)owner, (ushort)x,
        // (ushort)y, (ushort)hits, (ushort)type. The writer's field order is
        // NOT the send's argument order (`GolfHelper.cs:109` passes
        // owner, hits, type, 0f, x, y → number/2/3/5/6); the reader mirrors
        // the writer (`MessageBuffer.cs:4060-4064`).
        let g = GolfBallInCup {
            owner: 3,
            x: 1234,
            y: 567,
            hits: 7,
            ball_type: 520,
        };
        let mut body = vec![3];
        body.extend_from_slice(&1234u16.to_le_bytes());
        body.extend_from_slice(&567u16.to_le_bytes());
        body.extend_from_slice(&7u16.to_le_bytes());
        body.extend_from_slice(&520u16.to_le_bytes());
        let c = C2s::GolfBallInCup(g).encode();
        assert_eq!(c[2], 128);
        assert_eq!(&c[3..], &body);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::GolfBallInCup(d) => assert_eq!(d, g),
            other => panic!("expected 128, got {:?}", other.msg_id()),
        }
        // The host's relay (`MessageBuffer.cs:4067`) writes the same arm.
        let s = S2c::GolfBallInCup(g).encode();
        assert_eq!(s[2], 128);
        assert_eq!(&s[3..], &body);
        match S2c::decode(s[2], &mut NetReader::new(&s[3..])).expect("decode") {
            S2c::GolfBallInCup(d) => assert_eq!(d, g),
            other => panic!("expected 128, got {:?}", other.msg_id()),
        }
        // The swapped-pair trap: the send args are owner, hits, type, 0f,
        // x, y — a codec that wrote hits/type before x/y fails above; pin
        // the asymmetry with a second fixture (distinct ushort values).
        let g2 = GolfBallInCup {
            owner: 255,
            x: 0,
            y: 65535,
            hits: 65535,
            ball_type: 1,
        };
        let c2 = C2s::GolfBallInCup(g2).encode();
        assert_eq!(&c2[3..], &[255, 0, 0, 255, 255, 255, 255, 1, 0]);
        match C2s::decode(c2[2], &mut NetReader::new(&c2[3..])).expect("decode") {
            C2s::GolfBallInCup(d) => assert_eq!(d, g2),
            other => panic!("expected 128, got {:?}", other.msg_id()),
        }
    }

    /// The `27` arm (`NetMessage.cs:1774-1800`): flag3 (`type 12 / projPet /
    /// aiStyle 11 / netImportant`, `:1777`) bypasses the section filter;
    /// otherwise the client's section must be active.
    #[test]
    fn w4_g52_projectile_relays_by_flag3_or_section_activity() {
        let (server, mut socks) = relay_server_with_peers(2);
        for i in 1..=2 {
            server.set_state(i, slot_state::IN_WORLD);
            server.ensure_sections(i, 900, 600);
        }
        server.mark_section_checked(1, 1, 1, 2000);
        let ps = S2c::Projectile(Box::new(ProjectileState {
            key: projectile_key(1, 0, 1),
            x: 300.0,
            y: 300.0,
            vx: 4.0,
            vy: 0.0,
            kind: 1,
            ai0: None,
            ai1: None,
            banner_id: 0,
            damage: 10,
            knock_back: 2.0,
            original_damage: 10,
            ai2: None,
            update_active_only: false,
            force_new: false,
        }));
        let plain = RelayCtx::Projectile {
            ignores_sections: false,
            section: (1, 1),
        };
        server.relay_projectile(&ps, Some(2), plain, 2000);
        assert_eq!(drained_ids(&mut socks[0]), vec![id::PROJECTILE]);
        assert!(drained_ids(&mut socks[1]).is_empty());
        let flag3 = RelayCtx::Projectile {
            ignores_sections: true,
            section: (1, 1),
        };
        server.relay_projectile(&ps, None, flag3, 9000);
        assert_eq!(drained_ids(&mut socks[0]), vec![id::PROJECTILE]);
        assert_eq!(
            drained_ids(&mut socks[1]),
            vec![id::PROJECTILE],
            "flag3 clears the section cull for every client"
        );
        // The window expiry culls the plain shot again.
        server.relay_projectile(&ps, None, plain, 2061);
        assert!(drained_ids(&mut socks[0]).is_empty());
        assert!(drained_ids(&mut socks[1]).is_empty());
    }

    /// The `34/69` arm (`NetMessage.cs:1696-1707`) is the plain broadcast
    /// gate — no section filter, no State-3 bypass. The port's `69 ChestName`
    /// rides it; `34 ChestUpdates` has no port body yet.
    #[test]
    fn w4_g52_chest_name_relays_on_the_plain_broadcast_gate() {
        let (server, mut socks) = relay_server_with_peers(2);
        server.set_state(1, slot_state::IN_WORLD);
        server.set_state(2, slot_state::IN_WORLD);
        // No sections allocated at all — the 69 arm does not read them.
        let name = S2c::ChestName(ChestName {
            chest: 0,
            x: 3,
            y: 5,
            name: "loot".into(),
        });
        server.broadcast_except(&name, 1);
        assert!(drained_ids(&mut socks[0]).is_empty());
        assert_eq!(drained_ids(&mut socks[1]), vec![id::CHEST_NAME]);
    }

    /// `section_active_at`'s uint wrap + the 60-tick boundary
    /// (`RemoteClient.cs:223`, `ActiveSections.cs:65`), and the latch's
    /// out-of-grid refusal (`RemoteClient.cs:212`'s throw inside the try).
    #[test]
    fn w4_g52_section_predicates_wrap_and_refuse_out_of_grid() {
        assert!(section_active_at(1000, 1060), "the boundary is inclusive");
        assert!(!section_active_at(1000, 1061));
        assert!(
            section_active_at(u32::MAX - 10, 49),
            "the C# uint add wraps: MAX-10 + 60 = 49"
        );
        assert!(!section_active_at(u32::MAX - 10, 50));
        let (server, _socks) = relay_server_with_peers(1);
        server.set_state(1, slot_state::IN_WORLD);
        // Unallocated grid: both predicates refuse.
        assert!(!server.section_range(1, 1, 0, 0));
        assert!(!server.is_section_active(1, 0, 0, 0));
        server.ensure_sections(1, 900, 600);
        server.mark_section_sent(1, 0, 0);
        // `Netplay.GetSectionX(-5)` is 0 (C# truncates toward zero), so a
        // negative corner lands in the latched (0,0) section - the C#
        // `SectionRange` has no negative guard. The `20` apply still drops
        // it at the `WorldGen.InWorld(..., 3)` gate (L7-11/L7-12).
        assert!(server.section_range(1, 1, -5, -5));
        // The far corner still lands in the latched section.
        assert!(server.section_range(1, 1, 199, 149));
        assert!(!server.section_range(1, 1, 200, 150));
        // IsSectionActive clamps negatives onto (0,0) (ActiveSections.cs:53).
        server.mark_section_checked(1, 0, 0, 500);
        assert!(server.is_section_active(1, -3, -7, 560));
    }
    #[test]
    fn w4_d97_team_change_from_ui_byte_pin() {
        // `NetMessage.cs:970-974`'s `case 45: case 157:` fall-through: the
        // identical (byte)player, (byte)team pair — only the id byte differs.
        let t = TeamChange {
            player_id: 5,
            team: 3,
        };
        let body = [5u8, 3];
        let f = C2s::TeamChangeFromUi(t).encode();
        assert_eq!(f[2], 157);
        assert_eq!(&f[3..], &body);
        match C2s::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            C2s::TeamChangeFromUi(d) => assert_eq!(d, t),
            other => panic!("expected 157, got {:?}", other.msg_id()),
        }
        // Byte-identical to 45's frame apart from the id
        // (`MessageBuffer.cs:2325-2336`'s shared reader).
        let f45 = C2s::TeamChange(t).encode();
        assert_eq!(f45[2], 45);
        assert_eq!(&f45[3..], &f[3..]);
        // `MessageBuffer.cs:2325-2333` handles `case 45: case 157:` together,
        // so a client also decodes the UI id as the same `TeamChange` body
        // (a C# host broadcasts its own UI change as 157, `Main.cs:42764-42766`).
        match S2c::decode(157, &mut NetReader::new(&body)).expect("the shared case") {
            S2c::TeamChange(d) => assert_eq!(d, t),
            other => panic!("expected 45/157, got {:?}", other.msg_id()),
        }
    }
    #[test]
    fn s1_i_1_d94_wired_cannon_shot_round_trips() {
        // `NetMessage.cs:1403-1411` (case 108), verbatim field order:
        // (short)damage, float knockback, (short)x, (short)y, (short)angle,
        // (short)ammo, (byte)owner — the `SendData(108, owner, ..)` argument
        // order at `WorldGen.cs:50691`. Server→client, one addressee.
        let c = WiredCannonShot {
            damage: 300,
            knockback: 11.0,
            x: 1200,
            y: 450,
            angle: 4, // straight up (`WorldGen.cs`'s angle ladder 0..8)
            ammo: 5,  // the bunny cannon redirect gate is ammo 4 || 5
            owner: 2,
        };
        let f = S2c::WiredCannonShot(c).encode();
        assert_eq!(f[2], 108);
        let mut body = Vec::new();
        body.extend_from_slice(&300i16.to_le_bytes());
        body.extend_from_slice(&11.0f32.to_le_bytes());
        for v in [1200i16, 450, 4, 5] {
            body.extend_from_slice(&v.to_le_bytes());
        }
        body.push(2);
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::WiredCannonShot(d) => assert_eq!(d, c),
            other => panic!("expected 108, got {:?}", other.msg_id()),
    }
    }
    #[test]
    fn s1_i_1d93_mass_wire_operation_body_bytes() {
        // `NetMessage.cs:1412-1418` (case 109): (short)ps.X, (short)ps.Y,
        // (short)pe.X, (short)pe.Y, (byte)ToolMode. Client→server only — the
        // host arm (`MessageBuffer.cs:3774-3788`) runs the operation and
        // never relays the 109.
        let m = MassWireOperation {
            start_x: -12,
            start_y: 300,
            end_x: 45,
            end_y: -7,
            tool_mode: 0x21, // Red | Cutter (`WiresUI.cs:13-21`)
        };
        let mut body = Vec::new();
        body.extend_from_slice(&(-12i16).to_le_bytes());
        body.extend_from_slice(&300i16.to_le_bytes());
        body.extend_from_slice(&45i16.to_le_bytes());
        body.extend_from_slice(&(-7i16).to_le_bytes());
        body.push(0x21);
        let c = C2s::MassWireOperation(m).encode();
        assert_eq!(c[2], 109);
        assert_eq!(&c[3..], &body);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::MassWireOperation(d) => assert_eq!(d, m),
            other => panic!("expected 109, got {:?}", other.msg_id()),
        }
        // The C# has no server→client 109 send site.
        assert!(S2c::decode(109, &mut NetReader::new(&body)).is_none());
    }

    #[test]
    fn s1_i_1d93_mass_wire_operation_pay_body_bytes() {
        // `NetMessage.cs:1449-1453` (case 110): (short)itemType,
        // (short)count, (byte)player. Server→client only — the host bills
        // 530 then 849 (`Wiring.cs:441-442`); the client pays only its own
        // (`MessageBuffer.cs:3798`).
        let p = MassWireOperationPay {
            item_type: 530,
            count: 17,
            player: 2,
        };
        let mut body = Vec::new();
        body.extend_from_slice(&530i16.to_le_bytes());
        body.extend_from_slice(&17i16.to_le_bytes());
        body.push(2);
        let s = S2c::MassWireOperationPay(p).encode();
        assert_eq!(s[2], 110);
        assert_eq!(&s[3..], &body);
        match S2c::decode(s[2], &mut NetReader::new(&s[3..])).expect("decode") {
            S2c::MassWireOperationPay(d) => assert_eq!(d, p),
            other => panic!("expected 110, got {:?}", other.msg_id()),
        }
        // The actuator twin — the second bill of the pair.
        let p2 = MassWireOperationPay {
            item_type: 849,
            count: 0,
            player: 255,
        };
        let s2 = S2c::MassWireOperationPay(p2).encode();
        assert_eq!(&s2[3..], &[0x51, 0x03, 0, 0, 255]);
        match S2c::decode(s2[2], &mut NetReader::new(&s2[3..])).expect("decode") {
            S2c::MassWireOperationPay(d) => assert_eq!(d, p2),
            other => panic!("expected 110, got {:?}", other.msg_id()),
        }
        // The C# has no client→server 110 send site.
        assert!(C2s::decode(110, &mut NetReader::new(&body)).is_none());
    }

    // ---- W4-d96 (S1-I-1 player-family first half): per-id round trips ----
    // Each test pins the frame's id byte, the exact C# body bytes
    // (`NetMessage.cs`'s writer arms) and the decode round trip.

    /// `5 SyncEquipment` (`NetMessage.cs:199-222`): the id byte leads —
    /// `(byte)number, (short)slot, (short)stack, (byte)prefix, (short)type,
    /// BitsByte{favorited, blocked}`. The stack clamp (`:210-213`) and the
    /// `== 1` active test of 14 are pinned here too.
    #[test]
    fn w4_d96_inventory_leads_with_the_id_byte() {
        let item = NetItem {
            kind: 757,
            stack: 1,
            prefix: 81,
            favorited: true,
            blocked: false,
        };
        let mut body = vec![4];
        body.extend_from_slice(&12i16.to_le_bytes());
        body.extend_from_slice(&1i16.to_le_bytes());
        body.push(81);
        body.extend_from_slice(&757i16.to_le_bytes());
        body.push(1); // bit 0 favorited; bit 1 (blocked) clear
        let c = C2s::Inventory {
            player_id: 4,
            slot: 12,
            item,
        }
        .encode();
        assert_eq!(c[2], 5);
        assert_eq!(&c[3..], &body);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::Inventory {
                player_id,
                slot,
                item: d,
            } => {
                assert_eq!(player_id, 4);
                assert_eq!(slot, 12);
                assert_eq!(d, item);
            }
            other => panic!("expected 5, got {:?}", other.msg_id()),
        }
        // The S2c relay carries the same leading id (`NetMessage.cs:201`).
        let f = S2c::Inventory {
            player_id: 4,
            slot: 12,
            item,
        }
        .encode();
        assert_eq!(f[2], 5);
        assert_eq!(&f[3..], &body);
        // The C# assigns the raw `(short)stack` (`MessageBuffer.cs:424`);
        // only the WRITER floors it (`NetMessage.cs:210-213`), so a hostile
        // negative body reads back negative.
        let mut neg = vec![4];
        neg.extend_from_slice(&12i16.to_le_bytes());
        neg.extend_from_slice(&(-5i16).to_le_bytes());
        neg.push(0);
        neg.extend_from_slice(&757i16.to_le_bytes());
        neg.push(0);
        match C2s::decode(5, &mut NetReader::new(&neg)).expect("decode") {
            C2s::Inventory { item: d, .. } => assert_eq!(d.stack, -5),
            other => panic!("expected 5, got {:?}", other.msg_id()),
        }
    }

    /// `5 SyncEquipment` (`NetMessage.cs:205-223`): the writer canonicalises
    /// an empty item first — `if (item5.Name == "" || item5.stack == 0 ||
    /// item5.type == 0) item5.SetDefaults(0);` (`:206-209`) — so air writes
    /// `stack 0, prefix 0, type 0, favorited false`. A NEGATIVE stack does
    /// NOT trigger the gate: only the `num15 < 0 -> 0` clamp applies
    /// (`:210-215`), prefix/type/favorited ride verbatim.
    #[test]
    fn sync_equipment_canonicalises_an_empty_item() {
        let empty = NetItem {
            kind: 0,
            stack: 1,
            prefix: 81,
            favorited: true,
            blocked: false,
        };
        let mut air = vec![4];
        air.extend_from_slice(&12i16.to_le_bytes());
        air.extend_from_slice(&0i16.to_le_bytes()); // stack -> 0
        air.push(0); // prefix -> 0
        air.extend_from_slice(&0i16.to_le_bytes()); // type -> 0
        air.push(0); // favorited -> false
        let c = C2s::Inventory {
            player_id: 4,
            slot: 12,
            item: empty,
        }
        .encode();
        assert_eq!(c[2], 5);
        assert_eq!(&c[3..], &air);
        let f = S2c::Inventory {
            player_id: 4,
            slot: 12,
            item: empty,
        }
        .encode();
        assert_eq!(f[2], 5);
        assert_eq!(&f[3..], &air);

        // `stack == 0` with a real type also canonicalises (type -> 0);
        // bit 1 is the caller's `number3 != 0f`, not an item field.
        let zero_stack = NetItem {
            kind: 757,
            stack: 0,
            prefix: 81,
            favorited: true,
            blocked: true,
        };
        let mut zero = vec![4];
        zero.extend_from_slice(&12i16.to_le_bytes());
        zero.extend_from_slice(&0i16.to_le_bytes());
        zero.push(0);
        zero.extend_from_slice(&0i16.to_le_bytes());
        zero.push(2);
        let c = C2s::Inventory {
            player_id: 4,
            slot: 12,
            item: zero_stack,
        }
        .encode();
        assert_eq!(&c[3..], &zero);

        // A negative stack is not `stack == 0`: clamp only, verbatim rest.
        let neg = NetItem {
            kind: 757,
            stack: -5,
            prefix: 81,
            favorited: true,
            blocked: false,
        };
        let mut negb = vec![4];
        negb.extend_from_slice(&12i16.to_le_bytes());
        negb.extend_from_slice(&0i16.to_le_bytes());
        negb.push(81);
        negb.extend_from_slice(&757i16.to_le_bytes());
        negb.push(1);
        let f = S2c::Inventory {
            player_id: 4,
            slot: 12,
            item: neg,
        }
        .encode();
        assert_eq!(&f[3..], &negb);
    }

    /// `14 PlayerActive` (`NetMessage.cs:521-524`): `(byte)number +
    /// (byte)number2`; the read side tests the byte `== 1`
    /// (`MessageBuffer.cs:1122`), so 2 deactivates. Server→client only
    /// (`MessageBuffer.cs:1113-1146`).
    #[test]
    fn w4_d96_player_active_tests_the_byte_equals_one() {
        let f = S2c::PlayerActive {
            player_id: 3,
            active: true,
        }
        .encode();
        assert_eq!(f[2], 14);
        assert_eq!(&f[3..], &[3, 1]);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::PlayerActive { player_id, active } => {
                assert_eq!(player_id, 3);
                assert!(active);
            }
            other => panic!("expected 14, got {:?}", other.msg_id()),
        }
        // `num233 == 1` only (`MessageBuffer.cs:1070`): 2 is NOT active.
        match S2c::decode(14, &mut NetReader::new(&[3, 2])).expect("decode") {
            S2c::PlayerActive { active, .. } => assert!(!active),
            other => panic!("expected 14, got {:?}", other.msg_id()),
        }
        let c = C2s::PlayerActive {
            player_id: 3,
            active: false,
        }
        .encode();
        assert_eq!(c[2], 14);
        assert_eq!(&c[3..], &[3, 0]);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::PlayerActive { player_id, active } => {
                assert_eq!(player_id, 3);
                assert!(!active);
            }
            other => panic!("expected 14, got {:?}", other.msg_id()),
        }

    }

    // ---- W4-c27: the entity-state ids — byte-verbatim witnesses ----
    // Each test pins the frame's id byte, the exact C# body bytes
    // (`NetMessage.cs`'s writer arms) and the decode round trip.
    #[test]
    fn w4_c27_set_time_round_trips() {
        // `NetMessage.cs:537-542`: (byte)dayTime + (int)Main.time +
        // sunModY/moonModY, both `short` (`Main.cs:1185`/`:1187`).
        let t = SetTime {
            day_time: false,
            time: 32_400,
            sun_mod_y: -120,
            moon_mod_y: 45,
        };
        let f = S2c::SetTime(t).encode();
        assert_eq!(f[2], 18);
        let mut body = vec![0u8];
        body.extend_from_slice(&32_400i32.to_le_bytes());
        body.extend_from_slice(&(-120i16).to_le_bytes());
        body.extend_from_slice(&45i16.to_le_bytes());
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::SetTime(d) => assert_eq!(d, t),
            other => panic!("expected 18, got {:?}", other.msg_id()),
        }
        // `MessageBuffer.cs:1293`: the day flag is `== 1`, not `!= 0` —
        // a byte 2 reads as night.
        let mut body2 = vec![2u8];
        body2.extend_from_slice(&0i32.to_le_bytes());
        body2.extend_from_slice(&0i16.to_le_bytes());
        body2.extend_from_slice(&0i16.to_le_bytes());
        match S2c::decode(18, &mut NetReader::new(&body2)).expect("decode") {
            S2c::SetTime(d) => assert!(!d.day_time, "byte 2 is not day"),
            other => panic!("expected 18, got {:?}", other.msg_id()),
        }
        // Truncated bodies are malformed.
        assert!(S2c::decode(18, &mut NetReader::new(&[1, 0, 0])).is_none());
    }
    #[test]
    fn w4_c27_mana_effect_round_trips() {
        // `NetMessage.cs:975-978`: (byte)number + (short)number2.
        let m = ManaEffect {
            player_id: 5,
            amount: -40,
        };
        let mut body = vec![5u8];
        body.extend_from_slice(&(-40i16).to_le_bytes());
        let f = S2c::ManaEffect(m).encode();
        assert_eq!(f[2], 43);
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::ManaEffect(d) => assert_eq!(d, m),
            other => panic!("expected 43, got {:?}", other.msg_id()),
        }
        let c = C2s::ManaEffect(m).encode();
        assert_eq!(c[2], 43);
        assert_eq!(&c[3..], &body);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::ManaEffect(d) => assert_eq!(d, m),
            other => panic!("expected 43, got {:?}", other.msg_id()),
        }
        assert!(C2s::decode(43, &mut NetReader::new(&[5])).is_none());
    }
    #[test]
    fn w4_c27_misc_data_sync_round_trips() {
        // `NetMessage.cs:1010-1013`: (byte)number + (byte)number2.
        let d = MiscDataSync {
            player_id: 3,
            kind: 6,
        };
        let f = S2c::MiscDataSync(d).encode();
        assert_eq!(f[2], 51);
        assert_eq!(&f[3..], &[3, 6]);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::MiscDataSync(x) => assert_eq!(x, d),
            other => panic!("expected 51, got {:?}", other.msg_id()),
        }
        let c = C2s::MiscDataSync(d).encode();
        assert_eq!(c[2], 51);
        assert_eq!(&c[3..], &[3, 6]);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::MiscDataSync(x) => assert_eq!(x, d),
            other => panic!("expected 51, got {:?}", other.msg_id()),
        }
        assert!(C2s::decode(51, &mut NetReader::new(&[3])).is_none());
    }
    #[test]
    fn w4_c27_sync_dodge_round_trips() {
        // `NetMessage.cs:1077-1080`: (byte)number + (byte)number2.
        let d = SyncDodge {
            player_id: 4,
            kind: 5, // MysticSash (`Player.cs:38115`)
        };
        let f = S2c::SyncDodge(d).encode();
        assert_eq!(f[2], 62);
        assert_eq!(&f[3..], &[4, 5]);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::SyncDodge(x) => assert_eq!(x, d),
            other => panic!("expected 62, got {:?}", other.msg_id()),
        }
        let c = C2s::SyncDodge(d).encode();
        assert_eq!(c[2], 62);
        assert_eq!(&c[3..], &[4, 5]);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::SyncDodge(x) => assert_eq!(x, d),
            other => panic!("expected 62, got {:?}", other.msg_id()),
        }
        assert!(C2s::decode(62, &mut NetReader::new(&[4])).is_none());
    }
    #[test]
    fn w4_d96_player_spawn_leads_with_the_id_byte() {
        let s = PlayerSpawn {
            player_id: 6,
            x: 4200,
            y: 1100,
            respawn_timer: 300,
            deaths_pve: 3,
            deaths_pvp: 1,
            team: 2,
            spawn_context: 1,
        };
        let mut body = vec![6];
        body.extend_from_slice(&4200i16.to_le_bytes());
        body.extend_from_slice(&1100i16.to_le_bytes());
        body.extend_from_slice(&300i32.to_le_bytes());
        body.extend_from_slice(&3i16.to_le_bytes());
        body.extend_from_slice(&1i16.to_le_bytes());
        body.push(2);
        body.push(1);
        let c = C2s::PlayerSpawn(s).encode();
        assert_eq!(c[2], 12);
        assert_eq!(&c[3..], &body);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::PlayerSpawn(d) => assert_eq!(d, s),
            other => panic!("expected 12, got {:?}", other.msg_id()),
        }
        let f = S2c::PlayerSpawn(s).encode();
        assert_eq!(f[2], 12);
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::PlayerSpawn(d) => assert_eq!(d, s),
            other => panic!("expected 12, got {:?}", other.msg_id()),
        }
    }

    #[test]
    fn w4_d96_player_heal_round_trips() {
        let h = PlayerHeal {
            player_id: 3,
            amount: 42,
        };
        let mut body = vec![3];
        body.extend_from_slice(&42i16.to_le_bytes());
        let f = S2c::PlayerHeal(h).encode();
        assert_eq!(f[2], 35);
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::PlayerHeal(d) => assert_eq!(d, h),
            other => panic!("expected 35, got {:?}", other.msg_id()),
        }
        let c = C2s::PlayerHeal(h).encode();
        assert_eq!(c[2], 35);
        assert_eq!(&c[3..], &body);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::PlayerHeal(d) => assert_eq!(d, h),
            other => panic!("expected 35, got {:?}", other.msg_id()),
        }
    }

    // ---- S1-I-1 wave I: the item/chest-family region (21/22/30-34/80/81) ----

    /// `21 SyncItem` bit 3 — `enemyGrabDelayTime > 0` sets bit 3 and appends
    /// the clamped byte AFTER the shimmer tail (`NetMessage.cs:652`/
    /// `:660-668`); the reader consumes it (`MessageBuffer.cs:1455`/`:1459`).
    #[test]
    fn s1_i_1_item_state_enemy_grab_bit_round_trips() {
        let d = ItemState {
            slot: 12,
            x: 100.0,
            y: 200.0,
            vx: 1.5,
            vy: -0.5,
            stack: 3,
            prefix: 81,
            kind: 757,
            shimmered: false,
            shimmer_time: 0.0,
            enemy_grab_delay: 100,
            ownership: 0,
        };
        let f = S2c::ItemState(Box::new(d)).encode();
        assert_eq!(f[2], 21);
        let mut body = Vec::new();
        body.extend_from_slice(&12i16.to_le_bytes());
        for v in [100.0f32, 200.0, 1.5, -0.5] {
            body.extend_from_slice(&v.to_le_bytes());
        }
        body.extend_from_slice(&3i16.to_le_bytes());
        body.push(81);
        body.push(1 << 3); // bit 3 only — no shimmer tail
        body.extend_from_slice(&757i16.to_le_bytes());
        body.push(100); // the clamped enemy-grab byte, LAST
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::ItemState(back) => assert_eq!(*back, d),
            other => panic!("expected 21, got {:?}", other.msg_id()),
        }
        // Both bits set: the shimmer pair comes first, the enemy byte last
        // (`:660-668`'s order).
        let both = ItemState {
            shimmered: true,
            shimmer_time: 0.9,
            enemy_grab_delay: 255,
            ..d
        };
        let f = S2c::ItemState(Box::new(both)).encode();
        assert_eq!(f[3 + 2 + 16 + 2 + 1], (1 << 2) | (1 << 3));
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::ItemState(back) => assert_eq!(*back, both),
            other => panic!("expected 21, got {:?}", other.msg_id()),
        }
        // Zero delay writes NO tail byte and clears bit 3 (`:652`'s `> 0`).
        let none = ItemState {
            enemy_grab_delay: 0,
            ..d
        };
        let f = S2c::ItemState(Box::new(none)).encode();
        assert_eq!(f[3 + 2 + 16 + 2 + 1], 0);
        assert_eq!(f.len(), 3 + 2 + 16 + 2 + 1 + 1 + 2);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::ItemState(back) => assert_eq!(*back, none),
            other => panic!("expected 21, got {:?}", other.msg_id()),
        }
    }

    /// `34 ChestUpdates` (`NetMessage.cs:913-927`): byte action + three
    /// shorts + the fifth short — the host writes `number5`, the client a
    /// literal 0 (`:926`); the host reader zeroes it
    /// (`MessageBuffer.cs:1991-1994`), the client keeps it (`:1990`).
    #[test]
    fn s1_i_1_chest_updates_round_trips() {
        let u = ChestUpdates {
            action: 0,
            x: 120,
            y: 340,
            style: 4,
            chest: 17,
        };
        let f = S2c::ChestUpdates(u).encode();
        assert_eq!(f[2], 34);
        let mut body = vec![0];
        for v in [120i16, 340, 4, 17] {
            body.extend_from_slice(&v.to_le_bytes());
        }
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::ChestUpdates(d) => assert_eq!(d, u),
            other => panic!("expected 34, got {:?}", other.msg_id()),
        }
        // The client's destroy ask (`Player.cs:53787`): action 1, style and
        // index default to 0 — the writer's else branch (`:924-927`).
        let c = C2s::ChestUpdates(ChestUpdates {
            action: 1,
            x: 120,
            y: 340,
            style: 0,
            chest: 17, // ignored on the wire: the client writes 0
        })
        .encode();
        assert_eq!(c[2], 34);
        assert_eq!(&c[c.len() - 2..], &0i16.to_le_bytes());
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::ChestUpdates(d) => {
                assert_eq!(d.action, 1);
                assert_eq!((d.x, d.y, d.style, d.chest), (120, 340, 0, 0));
            }
            other => panic!("expected 34, got {:?}", other.msg_id()),
        }
        // The refusal relay: chest = -1 (`MessageBuffer.cs:2006`).
        let refused = ChestUpdates { chest: -1, ..u };
        let f = S2c::ChestUpdates(refused).encode();
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::ChestUpdates(d) => assert_eq!(d.chest, -1),
            other => panic!("expected 34, got {:?}", other.msg_id()),
        }
    }

    /// `81 CombatTextInt` (`NetMessage.cs:1192-1200`): float x, float y,
    /// `WriteRGB`'s R/G/B bytes (`Utils.cs:1369-1374`), `(int)` amount.
    /// Host→client only — no `C2s` arm (`MessageBuffer.cs:3319-3326` reads
    /// it at `netMode == 1` only).
    #[test]
    fn s1_i_1_combat_text_int_round_trips() {
        let t = CombatTextInt {
            x: 1234.5,
            y: -678.25,
            color: Rgb(100, 255, 100), // CombatText.HealLife
            amount: 42,
        };
        let f = S2c::CombatTextInt(t).encode();
        assert_eq!(f[2], 81);
        let mut body = Vec::new();
        body.extend_from_slice(&1234.5f32.to_le_bytes());
        body.extend_from_slice(&(-678.25f32).to_le_bytes());
        body.extend_from_slice(&[100, 255, 100]);
        body.extend_from_slice(&42i32.to_le_bytes());
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::CombatTextInt(d) => assert_eq!(d, t),
            other => panic!("expected 81, got {:?}", other.msg_id()),
        }
        // The reader truncates the floats to the Rectangle's ints
        // (`MessageBuffer.cs:3230-3231`'s `(int)ReadSingle()`).
        assert_eq!(t.x as i32, 1234);
        assert_eq!(t.y as i32, -678);
    }

    /// `35 PlayerHeal` (`NetMessage.cs:937-940`): byte player id + short
    /// amount; the host overrides the id to the sender and relays
    /// (`MessageBuffer.cs:2163-2166`/`:2174`).
    #[test]
    fn s1_i_1_player_heal_round_trips() {
        let h = PlayerHeal {
            player_id: 3,
            amount: 20,
        };
        let f = C2s::PlayerHeal(h).encode();
        assert_eq!(f[2], 35);
        let mut body = vec![3u8];
        body.extend_from_slice(&20i16.to_le_bytes());
        assert_eq!(&f[3..], &body);
        match C2s::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            C2s::PlayerHeal(d) => assert_eq!(d, h),
            other => panic!("expected 35, got {:?}", other.msg_id()),
        }
        let s = S2c::PlayerHeal(h).encode();
        assert_eq!(s[2], 35);
        assert_eq!(&s[3..], &body);
        match S2c::decode(s[2], &mut NetReader::new(&s[3..])).expect("decode") {
            S2c::PlayerHeal(d) => assert_eq!(d, h),
            other => panic!("expected 35, got {:?}", other.msg_id()),
        }
    }

    // ---- S1-I-1 projectile-family first half (W4-d93): 27/28/29/95 ----
    #[test]
    fn w4_f33_the_misc_data_sync_pair_round_trips() {
        let m = MiscDataSync {
            player_id: 3,
            kind: 5,
        };
        let f = C2s::MiscDataSync(m).encode();
        assert_eq!(f[2], 51, "MessageID.MiscDataSync");
        assert_eq!(&f[3..], &[3, 5], "the (player, kind) pair");
        match C2s::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            C2s::MiscDataSync(d) => {
                assert_eq!((d.player_id, d.kind), (3, 5));
            }
            other => panic!("expected 51, got {:?}", other.msg_id()),
        }
    }

    /// W4-f33 — the `4 PlayerInfo` bitsByte21 biome-torch trio
    /// (`NetMessage.cs:183-189` / `MessageBuffer.cs:367-372`): bit 0
    /// UsingBiomeTorches, bit 1 happyFunTorchTime, bit 2
    /// unlockedBiomeTorches ride the identity push's flags2.
    #[test]
    fn w4_f33_the_player_info_torch_trio_round_trips() {
        let mut pi = PlayerInfo::with_name(1, "TorchBearer");
        pi.flags2.set(0, true); // UsingBiomeTorches
        pi.flags2.set(1, true); // happyFunTorchTime
        pi.flags2.set(2, true); // unlockedBiomeTorches
        let f = C2s::PlayerInfo(pi.clone()).encode();
        match C2s::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            C2s::PlayerInfo(d) => {
                assert!(d.flags2.get(0), "bit 0 UsingBiomeTorches");
                assert!(d.flags2.get(1), "bit 1 happyFunTorchTime");
                assert!(d.flags2.get(2), "bit 2 unlockedBiomeTorches");
                // The artisan-bread bit (flags3 bit 6, the g90 lane) stays
                // independent of the trio.
                assert!(!d.flags3.get(6));
            }
            other => panic!("expected 4, got {:?}", other.msg_id()),
        }
    }



    // ---- W4-g52: the SendData relay arms (NetMessage.cs:1692-1826) ----








    // ---- S1-I-1 W4-f21: the net-id tail census witnesses (WRITTEN NOT RUN,
    // code-only). Each pins the id byte + the exact C# body bytes. ----
    #[test]
    fn w4_d96_talk_npc_round_trips() {
        let t = TalkNpc {
            player_id: 2,
            npc: 17,
        };
        let mut body = vec![2];
        body.extend_from_slice(&17i16.to_le_bytes());
        let f = S2c::TalkNpc(t).encode();
        assert_eq!(f[2], 40);
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::TalkNpc(d) => assert_eq!(d, t),
            other => panic!("expected 40, got {:?}", other.msg_id()),
        }
        let c = C2s::TalkNpc(t).encode();
        assert_eq!(c[2], 40);
        assert_eq!(&c[3..], &body);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::TalkNpc(d) => assert_eq!(d, t),
            other => panic!("expected 40, got {:?}", other.msg_id()),
        }
        // The close-conversation value (`Player.SetTalkNPC(-1)`).
        let off = TalkNpc {
            player_id: 2,
            npc: -1,
        };
        let mut body = vec![2];
        body.extend_from_slice(&(-1i16).to_le_bytes());
        let c = C2s::TalkNpc(off).encode();
        assert_eq!(&c[3..], &body);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::TalkNpc(d) => assert_eq!(d, off),
            other => panic!("expected 40, got {:?}", other.msg_id()),
        }
    }

    /// `36 SyncPlayerZone` (`NetMessage.cs:941-952`): `(byte)number +
    /// zone1..5 (BitsByte each) + (byte)townNPCs` — seven bytes, both
    /// directions (`MessageBuffer.cs:2178-2201`). `zone5[0]` is the faeling
    /// edge bit (`:2186`/`:2195-2198`).
    #[test]
    fn w4_d96_player_zone_round_trips() {
        let z = PlayerZone {
            player_id: 4,
            zone1: BitsByte(0b0000_0010), // jungle
            zone2: BitsByte(0b0001_0000),
            zone3: BitsByte(0b1000_0001),
            zone4: BitsByte(0b0010_0100),
            zone5: BitsByte(0b0000_0001), // the faeling edge bit
            town_npcs: 3,
        };
        let body = [4, 0x02, 0x10, 0x81, 0x24, 0x01, 3];
        let c = C2s::PlayerZone(z).encode();
        assert_eq!(c[2], 36);
        assert_eq!(&c[3..], &body);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::PlayerZone(d) => assert_eq!(d, z),
            other => panic!("expected 36, got {:?}", other.msg_id()),
        }
        let f = S2c::PlayerZone(z).encode();
        assert_eq!(f[2], 36);
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::PlayerZone(d) => assert_eq!(d, z),
            other => panic!("expected 36, got {:?}", other.msg_id()),
        }
        // All-zero zones (`Player.cs:1364-1372`'s defaults) stay seven bytes.
        let empty = PlayerZone {
            player_id: 0,
            ..Default::default()
        };
        let c = C2s::PlayerZone(empty).encode();
        assert_eq!(&c[3..], &[0, 0, 0, 0, 0, 0, 0]);
    }

    /// `41 ItemRotationAndAnimation` (`NetMessage.cs:964-969`):
    /// `(byte)number + itemRotation (float) + (short)itemAnimation +
    /// (short)itemAnimationMax` — nine bytes, both directions
    /// (`MessageBuffer.cs:2352-2354`).
    #[test]
    fn w4_d96_item_anim_round_trips() {
        let a = ItemAnim {
            player_id: 2,
            rotation: -0.75,
            animation: 18,
            animation_max: 24,
        };
        let mut body = vec![2];
        body.extend_from_slice(&(-0.75f32).to_le_bytes());
        body.extend_from_slice(&18i16.to_le_bytes());
        body.extend_from_slice(&24i16.to_le_bytes());
        let c = C2s::ItemAnim(a).encode();
        assert_eq!(c[2], 41);
        assert_eq!(&c[3..], &body);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::ItemAnim(d) => assert_eq!(d, a),
            other => panic!("expected 41, got {:?}", other.msg_id()),
        }
        let f = S2c::ItemAnim(a).encode();
        assert_eq!(f[2], 41);
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::ItemAnim(d) => assert_eq!(d, a),
            other => panic!("expected 41, got {:?}", other.msg_id()),
        }
    }

    /// `43 ManaEffect` (`NetMessage.cs:975-978`): `(byte)number +
    /// (short)number2`, both directions (`MessageBuffer.cs:2307-2324`) —
    /// `35 PlayerHeal`'s mana twin, byte-for-byte the same shape.
    #[test]
    fn w4_d96_mana_effect_round_trips() {
        let m = ManaEffect {
            player_id: 5,
            amount: 60,
        };
        let mut body = vec![5];
        body.extend_from_slice(&60i16.to_le_bytes());
        let c = C2s::ManaEffect(m).encode();
        assert_eq!(c[2], 43);
        assert_eq!(&c[3..], &body);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::ManaEffect(d) => assert_eq!(d, m),
            other => panic!("expected 43, got {:?}", other.msg_id()),
        }
        let f = S2c::ManaEffect(m).encode();
        assert_eq!(f[2], 43);
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::ManaEffect(d) => assert_eq!(d, m),
            other => panic!("expected 43, got {:?}", other.msg_id()),
        }
    }

    /// `16 PlayerLifeMana` (`NetMessage.cs:519-523`): the writer sends
    /// `(byte)number + (short)statLife + (short)statLifeMax` RAW; the read
    /// side floors `statLifeMax` at 20 (`MessageBuffer.cs:1107-1110`) and
    /// leaves `statLife` untouched (`dead = statLife <= 0` is the apply
    /// arm's derivation, `:1111`).
    #[test]
    fn w4_d96_player_hp_read_floors_the_max() {
        let raw = C2s::PlayerHp {
            player_id: 2,
            hp: -5,
            max_hp: 6,
        };
        let mut body = vec![2];
        body.extend_from_slice(&(-5i16).to_le_bytes());
        body.extend_from_slice(&6i16.to_le_bytes());
        let c = raw.encode();
        assert_eq!(c[2], 16);
        assert_eq!(&c[3..], &body, "the writer does not clamp");
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::PlayerHp {
                player_id,
                hp,
                max_hp,
            } => {
                assert_eq!(player_id, 2);
                assert_eq!(hp, -5, "statLife rides raw; dead is derived on apply");
                assert_eq!(max_hp, 20, "statLifeMax < 20 floors to 20 (:1107-1110)");
            }
            other => panic!("expected 16, got {:?}", other.msg_id()),
        }
        // The S2c relay arm clamps identically.
        let f = S2c::PlayerHp {
            player_id: 2,
            hp: 90,
            max_hp: 19,
        }
        .encode();
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::PlayerHp { max_hp, hp, .. } => {
                assert_eq!(max_hp, 20);
                assert_eq!(hp, 90);
            }
            other => panic!("expected 16, got {:?}", other.msg_id()),
        }
        // A legal max rides untouched.
        let ok = C2s::PlayerHp {
            player_id: 0,
            hp: 400,
            max_hp: 500,
        };
        let c = ok.encode();
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::PlayerHp {
                player_id,
                hp,
                max_hp,
            } => assert_eq!((player_id, hp, max_hp), (0, 400, 500)),
            other => panic!("expected 16, got {:?}", other.msg_id()),
        }
    }

    /// `13 PlayerControls`' conditional tails (`NetMessage.cs:492-508`):
    /// velocity (b2) then `(ushort)mount.Type` (b7) then the potion use+home
    /// Vector2 pair (c6) then the camera Vector2 (d5) — in that gate order,
    /// ahead of the port's render extension. The reader consumes them at
    /// the same positions (`MessageBuffer.cs:993-997`, `:1021-1038`, `:1051`).
    #[test]
    fn w4_d96_player_state_conditional_tails_verbatim() {
        let ps = PlayerState {
            player_id: 3,
            flags_a: BitsByte(0b0100_0000),
            flags_b: BitsByte(0b1000_0100), // velocity + mount
            flags_c: BitsByte(0b0100_0000), // potion return
            flags_d: BitsByte(0b0010_0000), // camera target
            selected_item: 2,
            x: 64.0,
            y: 96.0,
            vx: 1.5,
            vy: -2.5,
            mount_type: 12,
            potion_use: (10.0, 20.0),
            potion_home: (30.0, 40.0),
            camera_target: (50.0, 60.0),
            on_ground: true,
            leg_frame: 4,
            body_frame: 9,
            hp: 80,
            max_hp: 100,
            team: 0,
            dead: false,
            stat_life_max2: 420,
        };
        let mut body = vec![3, 0x40, 0x84, 0x40, 0x20, 2];
        for v in [64.0f32, 96.0, 1.5, -2.5] {
            body.extend_from_slice(&v.to_le_bytes());
        }
        body.extend_from_slice(&12u16.to_le_bytes()); // mount (b7)
        for v in [10.0f32, 20.0, 30.0, 40.0] {
            body.extend_from_slice(&v.to_le_bytes()); // potion pair (c6)
        }
        for v in [50.0f32, 60.0] {
            body.extend_from_slice(&v.to_le_bytes()); // camera (d5)
        }
        // The port's render extension rides AFTER the C# tails.
        body.push(1); // on_ground
        body.extend_from_slice(&4u32.to_le_bytes());
        body.extend_from_slice(&9u32.to_le_bytes());
        body.extend_from_slice(&80i32.to_le_bytes());
        body.extend_from_slice(&100i32.to_le_bytes());
        // Then the port's two-client extension: team (int) + dead (bool) +
        // stat_life_max2 (int, c2744-c2746).
        body.extend_from_slice(&0i32.to_le_bytes());
        body.push(0);
        body.extend_from_slice(&420i32.to_le_bytes());
        let c = C2s::PlayerState(ps).encode();
        assert_eq!(c[2], 13);
        assert_eq!(&c[3..], &body);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::PlayerState(d) => assert_eq!(d, ps),
            other => panic!("expected 13, got {:?}", other.msg_id()),
        }
        // All gates clear: the C# body is 15 bytes (id + 4 flags + selected +
        // position), the extension follows immediately.
        let bare = PlayerState {
            player_id: 1,
            x: 5.0,
            y: 6.0,
            ..Default::default()
        };
        let c = C2s::PlayerState(bare).encode();
        let mut body = vec![1, 0, 0, 0, 0, 0];
        body.extend_from_slice(&5.0f32.to_le_bytes());
        body.extend_from_slice(&6.0f32.to_le_bytes());
        assert_eq!(&c[3..3 + body.len()], &body);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::PlayerState(d) => assert_eq!(d, bare),
            other => panic!("expected 13, got {:?}", other.msg_id()),
        }
    }

    /// A vanilla 1.4.6.2 `13 PlayerControls` ends at the camera tail
    /// (`NetMessage.cs:511-514`, reader `MessageBuffer.cs:1103-1111`): the
    /// port's 22-byte render extension is absent and must default the
    /// extension fields instead of dropping the packet (AUDIT 18/a18-013).
    #[test]
    fn player_state_decodes_a_vanilla_csharp_13_body() {
        let mut body = vec![3, 0, 0, 0, 0, 2];
        body.extend_from_slice(&64.0f32.to_le_bytes());
        body.extend_from_slice(&96.0f32.to_le_bytes());
        let ps = match C2s::decode(13, &mut NetReader::new(&body)).expect("vanilla 13 decodes") {
            C2s::PlayerState(ps) => ps,
            other => panic!("expected 13, got {:?}", other.msg_id()),
        };
        assert_eq!((ps.player_id, ps.selected_item), (3, 2));
        assert_eq!((ps.x, ps.y), (64.0, 96.0));
        assert!(!ps.on_ground);
        assert_eq!((ps.leg_frame, ps.body_frame), (0, 0));
        assert_eq!((ps.hp, ps.max_hp, ps.team, ps.dead), (0, 0, 0, false));

        // With the camera Vector2 (flags_d bit 5) but still no extension.
        let mut body2 = vec![3, 0, 0, 0, 0b0010_0000, 2];
        for v in [64.0f32, 96.0, 50.0, 60.0] {
            body2.extend_from_slice(&v.to_le_bytes());
        }
        match S2c::decode(13, &mut NetReader::new(&body2)).expect("camera tail decodes") {
            S2c::PlayerState(ps) => {
                assert_eq!(ps.camera_target, (50.0, 60.0));
                assert_eq!((ps.hp, ps.max_hp, ps.team, ps.dead), (0, 0, 0, false));
            }
            other => panic!("expected 13, got {:?}", other.msg_id()),
        }

        // A partial extension tail is a truncated body and drops the frame.
        let mut body3 = body.clone();
        body3.push(1);
        assert!(C2s::decode(13, &mut NetReader::new(&body3)).is_none());
    }

    /// `4 SyncPlayer`'s difficulty bits (`NetMessage.cs:166-179`): 1 → bit 0,
    /// 2 → bit 1, 3 → bit **3**; bit 2 is `extraAccessory`. The reader maps
    /// them back the same way (`MessageBuffer.cs:323-341`).
    #[test]
    fn w4_d96_player_info_difficulty_bit_three() {
        let mut pi = PlayerInfo::with_name(1, "Jour");
        pi.flags1 = BitsByte(0b0000_1100); // difficulty 3 (bit 3) + extraAccessory (bit 2)
        let body = pi.write_to(NetWriter::open(id::PLAYER_INFO)).finish();
        // flags1 is the third-from-last byte (flags2, flags3 follow).
        let f1 = body[body.len() - 3];
        assert_eq!(f1, 0b0000_1100);
        let back = PlayerInfo::read_from(&mut NetReader::new(&body[3..])).expect("decode");
        assert!(back.flags1.get(3), "difficulty 3 rides bit 3, not bit 2");
        assert!(back.flags1.get(2), "bit 2 is extraAccessory");
        assert!(!back.flags1.get(0) && !back.flags1.get(1));
    }

    /// `36 SyncPlayerZone` (`NetMessage.cs:941-952`): byte player id, the
    /// five `BitsByte` zone words as their implicit bytes, `(byte)townNPCs`
    /// — the host relays and latches zone5[0]'s rising edge into
    /// `SpawnFaelings` (`MessageBuffer.cs:2186`/`:2195-2199`). The g48
    /// keep-one repointed d98's fixture onto d96's `BitsByte` zone fields
    /// (byte-identical wire).
    #[test]
    fn s1_i_1_player_zone_round_trips() {
        let z = PlayerZone {
            player_id: 1,
            zone1: BitsByte(0b1010_0101),
            zone2: BitsByte(0x00),
            zone3: BitsByte(0xFF),
            zone4: BitsByte(0b0000_0001),
            zone5: BitsByte(0b1000_0000),
            town_npcs: 7,
        };
        let f = C2s::PlayerZone(z).encode();
        assert_eq!(f[2], 36);
        assert_eq!(&f[3..], &[1, 0xA5, 0x00, 0xFF, 0x01, 0x80, 7]);
        match C2s::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            C2s::PlayerZone(d) => assert_eq!(d, z),
            other => panic!("expected 36, got {:?}", other.msg_id()),
        }
        let f = S2c::PlayerZone(z).encode();
        assert_eq!(f[2], 36);
        assert_eq!(&f[3..], &[1, 0xA5, 0x00, 0xFF, 0x01, 0x80, 7]);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::PlayerZone(d) => assert_eq!(d, z),
            other => panic!("expected 36, got {:?}", other.msg_id()),
        }
        // The zone5[0] edge bit the host's SpawnFaelings gate reads.
        assert_eq!(z.zone5.0 & 1, 0);
        let edge = PlayerZone { zone5: BitsByte(1), ..z };
        assert_eq!(edge.zone5.0 & 1, 1);
    }

    /// `22 ItemOwner` (`NetMessage.cs:675-685`): short slot, byte
    /// reserved-for, 7-bit hold, byte grab player, 7-bit grab delay, the
    /// position pair — `hold`/`grab_delay` at 300 pin the TWO-byte varint
    /// form (`0xAC 0x02`); the reader mirrors (`MessageBuffer.cs:1552-1562`).
    #[test]
    fn s1_i_1_item_owner_round_trips() {
        let o = ItemOwner {
            slot: 5,
            reserved_for: 2,
            hold: 300,
            grab_delay_player: 255,
            grab_delay: 300,
            x: 16.0,
            y: -32.5,
        };
        let f = S2c::ItemOwner(Box::new(o)).encode();
        assert_eq!(f[2], 22);
        let mut body = Vec::new();
        body.extend_from_slice(&5i16.to_le_bytes());
        body.extend_from_slice(&[2, 0xAC, 0x02, 255, 0xAC, 0x02]);
        body.extend_from_slice(&16.0f32.to_le_bytes());
        body.extend_from_slice(&(-32.5f32).to_le_bytes());
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::ItemOwner(back) => assert_eq!(*back, o),
            other => panic!("expected 22, got {:?}", other.msg_id()),
        }
        // The one-byte varint form: hold 15 / grab delay 100 (`:681`/`:683`).
        let small = ItemOwner { hold: 15, grab_delay: 100, ..o };
        let f = S2c::ItemOwner(Box::new(small)).encode();
        assert_eq!(&f[5..9], &[2, 15, 255, 100]);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::ItemOwner(back) => assert_eq!(*back, small),
            other => panic!("expected 22, got {:?}", other.msg_id()),
        }
    }

    /// `31 RequestChestOpen` (`NetMessage.cs:860-863`): two shorts, the
    /// chest tile's top-left; the host reads them at
    /// `MessageBuffer.cs:1873-1874`. Client→host only.
    #[test]
    fn s1_i_1_chest_open_request_round_trips() {
        let q = ChestOpenRequest { x: 100, y: -200 };
        let f = C2s::ChestOpenRequest(q).encode();
        assert_eq!(f[2], 31);
        let mut body = Vec::new();
        body.extend_from_slice(&100i16.to_le_bytes());
        body.extend_from_slice(&(-200i16).to_le_bytes());
        assert_eq!(&f[3..], &body);
        match C2s::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            C2s::ChestOpenRequest(d) => assert_eq!(d, q),
            other => panic!("expected 31, got {:?}", other.msg_id()),
        }
    }

    /// `32 SyncChestItem` (`NetMessage.cs:864-877`): short chest, byte slot,
    /// short stack, byte prefix, short type — the stack comes BEFORE the
    /// prefix, the type last (the name-null zeroing is the writer's job).
    /// Both directions share the layout (`MessageBuffer.cs:1899-1903`).
    #[test]
    fn s1_i_1_chest_item_round_trips() {
        let c = ChestItem { chest: 2, slot: 9, stack: 250, prefix: 81, kind: 757 };
        let mut body = Vec::new();
        body.extend_from_slice(&2i16.to_le_bytes());
        body.push(9);
        body.extend_from_slice(&250i16.to_le_bytes());
        body.push(81);
        body.extend_from_slice(&757i16.to_le_bytes());
        let f = C2s::ChestItem(c).encode();
        assert_eq!(f[2], 32);
        assert_eq!(&f[3..], &body);
        match C2s::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            C2s::ChestItem(d) => assert_eq!(d, c),
            other => panic!("expected 32, got {:?}", other.msg_id()),
        }
        let f = S2c::ChestItem(c).encode();
        assert_eq!(f[2], 32);
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::ChestItem(d) => assert_eq!(d, c),
            other => panic!("expected 32, got {:?}", other.msg_id()),
        }
    }

    /// `33 SyncPlayerChest` (`NetMessage.cs:887-920`,
    /// `MessageBuffer.cs:1995-2012`): three shorts + the length byte; a
    /// `1..=20` name rides `BinaryWriter.Write(string)` (7-bit length +
    /// UTF-8), `0` writes no text, `255` the refusal. The reader zeroes any
    /// other length (`num24 = 0`, `:2010`) and re-derives the accepted
    /// length from the read text.
    #[test]
    fn s1_i_1_player_chest_round_trips() {
        let c = PlayerChest { chest: 3, x: 100, y: 200, name_len: 5, name: "chest".into() };
        let mut body = Vec::new();
        body.extend_from_slice(&3i16.to_le_bytes());
        body.extend_from_slice(&100i16.to_le_bytes());
        body.extend_from_slice(&200i16.to_le_bytes());
        body.push(5);
        body.push(5); // the string's own 7-bit length byte
        body.extend_from_slice(b"chest");
        let f = C2s::PlayerChest(c.clone()).encode();
        assert_eq!(f[2], 33);
        assert_eq!(&f[3..], &body);
        match C2s::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            C2s::PlayerChest(d) => assert_eq!(d, c),
            other => panic!("expected 33, got {:?}", other.msg_id()),
        }
        let f = S2c::PlayerChest(c.clone()).encode();
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::PlayerChest(d) => assert_eq!(d, c),
            other => panic!("expected 33, got {:?}", other.msg_id()),
        }
        // `0`/`255` write NO text after the length byte (`:906-910`).
        for len in [0u8, 255] {
            let bare = PlayerChest { name_len: len, name: String::new(), ..c.clone() };
            let f = C2s::PlayerChest(bare.clone()).encode();
            assert_eq!(f.len(), 3 + 7);
            assert_eq!(f[9], len);
            match C2s::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
                C2s::PlayerChest(d) => assert_eq!(d, bare),
                other => panic!("expected 33, got {:?}", other.msg_id()),
            }
        }
        // A stray length (e.g. 21) reads as "no name", `num24 = 0`
        // (`MessageBuffer.cs:1932-1935`); 255 keeps its refusal value.
        let mut stray = Vec::new();
        stray.extend_from_slice(&3i16.to_le_bytes());
        stray.extend_from_slice(&100i16.to_le_bytes());
        stray.extend_from_slice(&200i16.to_le_bytes());
        stray.push(21);
        match C2s::decode(33, &mut NetReader::new(&stray)).expect("decode") {
            C2s::PlayerChest(d) => {
                assert_eq!(d.name_len, 0);
                assert_eq!(d.name, "");
            }
            other => panic!("expected 33, got {:?}", other.msg_id()),
        }
    }

    /// `80 SyncPlayerChestIndex` (`NetMessage.cs:1175-1178`): byte player
    /// id + short chest index; the client's `-3..8000` range gate lives in
    /// the apply arm (`MessageBuffer.cs:3221`, netglue). Host→client only.
    #[test]
    fn s1_i_1_player_chest_index_round_trips() {
        for chest in [-3i16, -1, 0, 7999] {
            let ci = PlayerChestIndex { player_id: 3, chest };
            let f = S2c::PlayerChestIndex(ci).encode();
            assert_eq!(f[2], 80);
            let mut body = vec![3u8];
            body.extend_from_slice(&chest.to_le_bytes());
            assert_eq!(&f[3..], &body);
            match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
                S2c::PlayerChestIndex(d) => assert_eq!(d, ci),
                other => panic!("expected 80, got {:?}", other.msg_id()),
            }
        }
    }

    // ---- W4-g50 (S1-I-4 lane 3): the 81-120 apply region ----
    // WRITTEN NOT RUN (code-only swarm, no compiler) — the byte pins follow
    // the d89-d100 convention: the frame's id byte + the exact C# body bytes.

    /// `81 CombatTextInt` (`NetMessage.cs:1192-1200`): float x, float y,
    /// `WriteRGB`'s R/G/B bytes (`Utils.cs:1369-1374`), `(int)` amount.
    /// Host→client only — no `C2s` arm (`MessageBuffer.cs:3319-3326` reads
    /// it at `netMode == 1` only).
    #[test]
    fn w4_g50_combat_text_int_round_trips() {
        let t = CombatTextInt {
            x: 1234.5,
            y: -678.25,
            color: Rgb(100, 255, 100), // CombatText.HealLife
            amount: 42,
        };
        let f = S2c::CombatTextInt(t).encode();
        assert_eq!(f[2], 81);
        let mut body = Vec::new();
        body.extend_from_slice(&1234.5f32.to_le_bytes());
        body.extend_from_slice(&(-678.25f32).to_le_bytes());
        body.extend_from_slice(&[100, 255, 100]);
        body.extend_from_slice(&42i32.to_le_bytes());
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::CombatTextInt(d) => assert_eq!(d, t),
            other => panic!("expected 81, got {:?}", other.msg_id()),
        }
        // The reader truncates the floats to the Rectangle's ints
        // (`MessageBuffer.cs:3230-3231`'s `(int)ReadSingle()`).
        assert_eq!(t.x as i32, 1234);
        assert_eq!(t.y as i32, -678);
    }

    /// `119 CombatTextString` (`NetMessage.cs:1188-1196`): the 81 twin —
    /// float x, float y, RGB, then the `NetworkText` (literal mode: the mode
    /// byte 0 + `BinaryWriter.Write(string)`). Host→client only
    /// (`MessageBuffer.cs:3235-3242`).
    #[test]
    fn w4_g50_combat_text_string_round_trips() {
        let t = CombatTextString {
            x: -12.5,
            y: 900.75,
            color: Rgb(255, 160, 80), // CombatText.DamagedHostile
            text: NetText::literal("Belsin was slain..."),
        };
        let f = S2c::CombatTextString(t.clone()).encode();
        assert_eq!(f[2], 119);
        let mut body = Vec::new();
        body.extend_from_slice(&(-12.5f32).to_le_bytes());
        body.extend_from_slice(&900.75f32.to_le_bytes());
        body.extend_from_slice(&[255, 160, 80]);
        body.push(0); // NetworkText literal mode (`NetworkText.cs:65-70`)
        body.push(19); // BinaryWriter's 7-bit length of "Belsin was slain..."
        body.extend_from_slice(b"Belsin was slain...");
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::CombatTextString(d) => assert_eq!(d, t),
            other => panic!("expected 119, got {:?}", other.msg_id()),
        }
        // A truncated body (no text) is malformed, not a partial frame.
        assert!(S2c::decode(119, &mut NetReader::new(&body[..11])).is_none());
    }

    /// `84 PlayerStealth` (`NetMessage.cs:1197-1204`): byte player id +
    /// float stealth. Both directions — the host forces the id to the
    /// sender and relays (`MessageBuffer.cs:3249-3258`).
    #[test]
    fn w4_g50_player_stealth_round_trips() {
        let s = PlayerStealth {
            player_id: 2,
            stealth: 0.375,
        };
        let f = S2c::PlayerStealth(s).encode();
        assert_eq!(f[2], 84);
        let mut body = vec![2u8];
        body.extend_from_slice(&0.375f32.to_le_bytes());
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::PlayerStealth(d) => assert_eq!(d, s),
            other => panic!("expected 84, got {:?}", other.msg_id()),
        }
        let c = C2s::PlayerStealth(s).encode();
        assert_eq!(c[2], 84);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::PlayerStealth(d) => assert_eq!(d, s),
            other => panic!("expected 84, got {:?}", other.msg_id()),
        }
        // The C# default (`Player.cs:1562`): a fresh peer snapshot is 1f.
        assert_eq!(PlayerNet::default().stealth, 1.0);
    }

    /// `92 SyncExtraValue` (`NetMessage.cs:1321-1326`): short npc, int
    /// value, two floats — the writer's number3/number4 are floats and the
    /// reader `ReadSingle`s them (`MessageBuffer.cs:3444-3447`). A DELTA in
    /// on the client leg, the TOTAL out on the host leg.
    #[test]
    fn w4_g50_npc_extra_value_round_trips() {
        let e = NpcExtraValue {
            npc: 17,
            value: -250,
            x: 123.5,
            y: -67.25,
        };
        let c = C2s::NpcExtraValue(e).encode();
        assert_eq!(c[2], 92);
        let mut body = Vec::new();
        body.extend_from_slice(&17i16.to_le_bytes());
        body.extend_from_slice(&(-250i32).to_le_bytes());
        body.extend_from_slice(&123.5f32.to_le_bytes());
        body.extend_from_slice(&(-67.25f32).to_le_bytes());
        assert_eq!(&c[3..], &body);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::NpcExtraValue(d) => assert_eq!(d, e),
            other => panic!("expected 92, got {:?}", other.msg_id()),
        }
        let f = S2c::NpcExtraValue(e).encode();
        assert_eq!(f[2], 92);
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::NpcExtraValue(d) => assert_eq!(d, e),
            other => panic!("expected 92, got {:?}", other.msg_id()),
        }
    }

    /// `86 TileEntitySharing` (`NetMessage.cs:1216-1225`): int id, bool
    /// present, then the `networkSend: true` record — type byte, position
    /// shorts, extra data, NO id (`TileEntity.cs:188-197`). The item-frame
    /// record is the raw triple (no presence byte, `TEItemFrame.cs:40-45`).
    #[test]
    fn w4_g50_tile_entity_sharing_round_trips() {
        use tr_core::tile_entities::{TeData, TeItem, TeKind, TileEntity};
        let e = TileEntity {
            id: 7,
            x: 120,
            y: 340,
            kind: TeKind::ItemFrame,
            data: TeData::Item(Some(TeItem {
                kind: 29,
                prefix: 81,
                stack: 1,
            })),
        };
        let mut w = tr_core::binio::Writer::new();
        e.write_net(&mut w);
        let record = w.into_inner();
        // type 1, x 120, y 340, then the triple (29, 81, 1) — 9 bytes, no id.
        let mut expect = vec![1u8];
        expect.extend_from_slice(&120i16.to_le_bytes());
        expect.extend_from_slice(&340i16.to_le_bytes());
        expect.extend_from_slice(&29i16.to_le_bytes());
        expect.push(81);
        expect.extend_from_slice(&1i16.to_le_bytes());
        assert_eq!(record, expect);
        let t = TileEntitySharing {
            id: 7,
            record: record.clone(),
        };
        let f = S2c::TileEntitySharing(t.clone()).encode();
        assert_eq!(f[2], 86);
        let mut body = Vec::new();
        body.extend_from_slice(&7i32.to_le_bytes());
        body.push(1); // present
        body.extend_from_slice(&record);
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::TileEntitySharing(d) => assert_eq!(d, t),
            other => panic!("expected 86, got {:?}", other.msg_id()),
        }
        // The record decodes back to the entity (the id rides the body head).
        // `Item.Prefix(byte)` on the decode path (`TEItemFrame.cs:50-51`,
        // `Item.cs:505-512`): kind 29 (Life Crystal) is not prefixable, so the
        // wire byte 81 collapses to 0 — install the tr-app validator so the
        // check is deterministic regardless of test order.
        crate::prefix::install_te_prefix_validator();
        let back = TileEntity::read_net(&mut tr_core::binio::Reader::new(&record))
            .expect("record decodes");
        assert_eq!(back.kind, TeKind::ItemFrame);
        assert_eq!((back.x, back.y), (120, 340));
        assert_eq!(
            back.data,
            TeData::Item(Some(TeItem {
                kind: 29,
                prefix: 0,
                stack: 1,
            })),
            "a non-prefixable TE item drops its wire prefix (Item.cs:505-512)"
        );
        // The removal shape: id + false, no record.
        let gone = TileEntitySharing {
            id: 7,
            record: Vec::new(),
        };
        let f = S2c::TileEntitySharing(gone.clone()).encode();
        assert_eq!(f.len(), 3 + 4 + 1);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::TileEntitySharing(d) => assert_eq!(d, gone),
            other => panic!("expected 86, got {:?}", other.msg_id()),
        }
        // `present = true` with an EMPTY record is a dropped frame, never
        // a removal: the C# calls `TileEntity.Read` (`MessageBuffer.cs:3382`),
        // which throws on the empty stream and `NetMessage.cs:2676-2679`
        // swallows the exception (AUDIT 18/a18-222).
        let mut hostile = 7i32.to_le_bytes().to_vec();
        hostile.push(1);
        assert!(S2c::decode(86, &mut NetReader::new(&hostile)).is_none());
    }

    /// `87 TileEntityPlacement` (`NetMessage.cs:1227-1231`): short x, short
    /// y, byte type. Client→host only (`MessageBuffer.cs:3294-3305`).
    #[test]
    fn w4_g50_tile_entity_placement_round_trips() {
        let p = TileEntityPlacement {
            x: 120,
            y: 340,
            kind: 1, // TEItemFrame
        };
        let c = C2s::TileEntityPlacement(p).encode();
        assert_eq!(c[2], 87);
        let mut body = Vec::new();
        body.extend_from_slice(&120i16.to_le_bytes());
        body.extend_from_slice(&340i16.to_le_bytes());
        body.push(1);
        assert_eq!(&c[3..], &body);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::TileEntityPlacement(d) => assert_eq!(d, p),
            other => panic!("expected 87, got {:?}", other.msg_id()),
        }
    }

    /// `88 ItemTweaker` (`NetMessage.cs:1232-1296`): short slot, BitsByte,
    /// the gated fields in bit order; bit 7 opens the second BitsByte.
    /// Host→client only (`MessageBuffer.cs:3306-3376`).
    #[test]
    fn w4_g50_item_tweaker_round_trips() {
        // A full tweak: every flag set, both BitsBytes.
        let mut flags = BitsByte::new();
        for i in 0..8 {
            flags.set(i, true);
        }
        let mut flags2 = BitsByte::new();
        // The C# second BitsByte uses bits 2..5 only (`NetMessage.cs:1280-1299`).
        for i in 2..6 {
            flags2.set(i, true);
        }
        let t = ItemTweaker {
            slot: 12,
            flags,
            color: 0xFF804020,
            damage: 35,
            knockback: 6.5,
            use_animation: 20,
            use_time: 15,
            shoot: 29,
            shoot_speed: 12.0,
            flags2,
            scale: 1.25,
            ammo: 4,
            use_ammo: 5,
            not_ammo: true,
        };
        let f = S2c::ItemTweaker(t).encode();
        assert_eq!(f[2], 88);
        let mut body = Vec::new();
        body.extend_from_slice(&12i16.to_le_bytes());
        body.push(0xFF); // flags
        body.extend_from_slice(&0xFF804020u32.to_le_bytes());
        body.extend_from_slice(&35u16.to_le_bytes());
        body.extend_from_slice(&6.5f32.to_le_bytes());
        body.extend_from_slice(&20u16.to_le_bytes());
        body.extend_from_slice(&15u16.to_le_bytes());
        body.extend_from_slice(&29i16.to_le_bytes());
        body.extend_from_slice(&12.0f32.to_le_bytes());
        body.push(0x3C); // flags2 (bits 2-5)
        body.extend_from_slice(&1.25f32.to_le_bytes());
        body.extend_from_slice(&4i16.to_le_bytes());
        body.extend_from_slice(&5i16.to_le_bytes());
        body.push(1); // not_ammo
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::ItemTweaker(d) => assert_eq!(d, t),
            other => panic!("expected 88, got {:?}", other.msg_id()),
        }
        // A minimal tweak: only the damage flag — no second BitsByte.
        let mut flags = BitsByte::new();
        flags.set(1, true);
        let t = ItemTweaker {
            slot: 0,
            flags,
            damage: 10,
            ..Default::default()
        };
        let f = S2c::ItemTweaker(t).encode();
        let mut body = Vec::new();
        body.extend_from_slice(&0i16.to_le_bytes());
        body.push(0x02);
        body.extend_from_slice(&10u16.to_le_bytes());
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::ItemTweaker(d) => assert_eq!(d, t),
            other => panic!("expected 88, got {:?}", other.msg_id()),
        }
    }

    /// `89 ItemFrameTryPlacing` (`NetMessage.cs:1297-1306`): short x, short
    /// y, short type, byte prefix, short stack. Client→host only
    /// (`MessageBuffer.cs:3377-3393`).
    #[test]
    fn w4_g50_item_frame_try_placing_round_trips() {
        let p = TryPlacingItem {
            x: 120,
            y: 340,
            kind: 29,
            prefix: 81,
            stack: 1,
        };
        let c = C2s::ItemFrameTryPlacing(p).encode();
        assert_eq!(c[2], 89);
        let mut body = Vec::new();
        body.extend_from_slice(&120i16.to_le_bytes());
        body.extend_from_slice(&340i16.to_le_bytes());
        body.extend_from_slice(&29i16.to_le_bytes());
        body.push(81);
        body.extend_from_slice(&1i16.to_le_bytes());
        assert_eq!(&c[3..], &body);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::ItemFrameTryPlacing(d) => assert_eq!(d, p),
            other => panic!("expected 89, got {:?}", other.msg_id()),
        }
    }

    /// `90 SpawnInstancedItem` (`NetMessage.cs:646-669`'s shared `case 21:
    /// case 90:`): the body is the 21 ItemDrop verbatim — slot, position,
    /// velocity, stack, prefix, flags, type (+ the shimmer tail on bit 2).
    #[test]
    fn w4_g50_spawn_instanced_item_is_the_21_body() {
        let d = ItemState {
            slot: 12,
            x: 100.5,
            y: 200.25,
            vx: 1.5,
            vy: -2.2,
            stack: 3,
            prefix: 81,
            kind: 29,
            shimmered: false,
            shimmer_time: 0.0,
            enemy_grab_delay: 0,
            ownership: 0,
        };
        let f = S2c::SpawnInstancedItem(Box::new(d)).encode();
        assert_eq!(f[2], 90);
        // Byte-identical to the 21 frame apart from the id byte.
        let g = S2c::ItemState(Box::new(d)).encode();
        assert_eq!(g[2], 21);
        assert_eq!(&f[3..], &g[3..]);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::SpawnInstancedItem(back) => assert_eq!(*back, d),
            other => panic!("expected 90, got {:?}", other.msg_id()),
        }
    }

    /// `91 SyncEmoteBubble` (`NetMessage.cs:1312-1349`): int id, byte anchor
    /// kind, the PER-KIND anchor payload (0 NPC `(ushort)` / 1 Player
    /// `(byte)` / 2 Projectile `(int)` / 3 none), then lifeTime and the emote
    /// byte — no metadata tail (`MessageBuffer.cs:3486-3516`).
    /// AUDIT a14-g06-4 / a14-n08-2 / a14-n08-3 / a14-n10-3.
    #[test]
    fn w4_g50_emote_bubble_round_trips() {
        // A player anchor writes ONE byte (`NetMessage.cs:1332-1336`).
        let b = EmoteBubble {
            id: 42,
            anchor_kind: 1,
            anchor_index: 3,
            life_time: 360,
            emote: 17,
            metadata: 0,
        };
        let f = S2c::EmoteBubble(b).encode();
        assert_eq!(f[2], 91);
        let mut body = Vec::new();
        body.extend_from_slice(&42i32.to_le_bytes());
        body.push(1);
        body.push(3); // (byte)whoAmI
        body.extend_from_slice(&360u16.to_le_bytes());
        body.push(17);
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::EmoteBubble(d) => assert_eq!(d, b),
            other => panic!("expected 91, got {:?}", other.msg_id()),
        }
        // An NPC anchor keeps the `(ushort)`.
        let npc = EmoteBubble {
            id: 43,
            anchor_kind: 0,
            anchor_index: 512,
            life_time: 360,
            emote: 4,
            metadata: 0,
        };
        let f = S2c::EmoteBubble(npc).encode();
        assert_eq!(&f[3 + 5..], &[0, 2, 0x68, 0x01, 4]);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::EmoteBubble(d) => assert_eq!(d, npc),
            other => panic!("expected 91, got {:?}", other.msg_id()),
        }
        // A projectile anchor rides the full 4-byte ProjectileKey
        // (`NetMessage.cs:1336` writes `(int)key`; the spawner/index/generation
        // bits all survive — no u16 truncation).
        let proj = EmoteBubble {
            id: 44,
            anchor_kind: 2,
            anchor_index: 0x1234_5678,
            life_time: 200,
            emote: 9,
            metadata: 0,
        };
        let f = S2c::EmoteBubble(proj).encode();
        assert_eq!(&f[3 + 5..], &[0x78, 0x56, 0x34, 0x12, 200, 0, 9]);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::EmoteBubble(d) => assert_eq!(d, proj),
            other => panic!("expected 91, got {:?}", other.msg_id()),
        }
        // A non-entity anchor (kind 3) writes no index at all.
        let none = EmoteBubble {
            id: 45,
            anchor_kind: 3,
            anchor_index: 0,
            life_time: 120,
            emote: 2,
            metadata: 0,
        };
        let f = S2c::EmoteBubble(none).encode();
        assert_eq!(&f[3 + 5..], &[120, 0, 2]);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::EmoteBubble(d) => assert_eq!(d, none),
            other => panic!("expected 91, got {:?}", other.msg_id()),
        }
        // The removal shape: id + 255, no tail.
        let gone = EmoteBubble::removal(42);
        let f = S2c::EmoteBubble(gone).encode();
        assert_eq!(f.len(), 3 + 4 + 1);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::EmoteBubble(d) => assert_eq!(d, gone),
            other => panic!("expected 91, got {:?}", other.msg_id()),
        }
        // The negative emote: `(byte)(-1)` and NO metadata short after it.
        let neg = EmoteBubble {
            id: 7,
            anchor_kind: 0,
            anchor_index: 5,
            life_time: 180,
            emote: -1,
            metadata: 22,
        };
        let f = S2c::EmoteBubble(neg).encode();
        let mut body = Vec::new();
        body.extend_from_slice(&7i32.to_le_bytes());
        body.push(0);
        body.extend_from_slice(&5u16.to_le_bytes());
        body.extend_from_slice(&180u16.to_le_bytes());
        body.push(0xFF); // (byte)(-1)
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::EmoteBubble(d) => {
                assert_eq!(d.emote, 255, "the read byte widens unsigned");
                assert_eq!(d.metadata, 0, "the dead gate drops the tail");
            }
            other => panic!("expected 91, got {:?}", other.msg_id()),
        }
    }

    /// `95 MurderSomeoneElsesPortal` (`NetMessage.cs:1363-1366`): ushort
    /// owner + byte form. Client→host only (`MessageBuffer.cs:3612-3630`).
    #[test]
    fn w4_g50_murder_portal_round_trips() {
        let c = C2s::MurderPortal { owner: 3, form: 1 }.encode();
        assert_eq!(c[2], 95);
        let mut body = Vec::new();
        body.extend_from_slice(&3u16.to_le_bytes());
        body.push(1);
        assert_eq!(&c[3..], &body);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::MurderPortal { owner, form } => assert_eq!((owner, form), (3, 1)),
            other => panic!("expected 95, got {:?}", other.msg_id()),
        }
    }

    /// `96 TeleportPlayerThroughPortal` (`NetMessage.cs:1367-1376`): byte
    /// player, short color, dest Vector2, live-velocity Vector2 — the
    /// velocity is the entity's CURRENT velocity, not the destination
    /// echoed back. Both directions (`MessageBuffer.cs:3631-3651`).
    #[test]
    fn w4_g50_player_portal_teleport_round_trips() {
        let p = PlayerPortalTeleport {
            player: 2,
            color_index: 5,
            x: 1234.5,
            y: -678.25,
            velocity_x: 3.5,
            velocity_y: -1.25,
        };
        let mut body = Vec::new();
        body.push(2);
        body.extend_from_slice(&5i16.to_le_bytes());
        body.extend_from_slice(&1234.5f32.to_le_bytes());
        body.extend_from_slice(&(-678.25f32).to_le_bytes());
        body.extend_from_slice(&3.5f32.to_le_bytes());
        body.extend_from_slice(&(-1.25f32).to_le_bytes());
        let c = C2s::PlayerPortalTeleport(p).encode();
        assert_eq!(c[2], 96);
        assert_eq!(&c[3..], &body);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::PlayerPortalTeleport(d) => assert_eq!(d, p),
            other => panic!("expected 96, got {:?}", other.msg_id()),
        }
        let f = S2c::PlayerPortalTeleport(p).encode();
        assert_eq!(f[2], 96);
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::PlayerPortalTeleport(d) => assert_eq!(d, p),
            other => panic!("expected 96, got {:?}", other.msg_id()),
        }
    }

    /// `99 MinionRestTargetUpdate` (`NetMessage.cs:1383-1386`): byte player
    /// + WriteVector2. Both directions — the host forces the id and relays
    /// (`MessageBuffer.cs:3664-3677`).
    #[test]
    fn w4_g50_minion_rest_target_round_trips() {
        let m = MinionRestTarget {
            player_id: 2,
            x: 320.5,
            y: 640.25,
        };
        let mut body = vec![2u8];
        body.extend_from_slice(&320.5f32.to_le_bytes());
        body.extend_from_slice(&640.25f32.to_le_bytes());
        let c = C2s::MinionRestTarget(m).encode();
        assert_eq!(c[2], 99);
        assert_eq!(&c[3..], &body);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::MinionRestTarget(d) => assert_eq!(d, m),
            other => panic!("expected 99, got {:?}", other.msg_id()),
        }
        let f = S2c::MinionRestTarget(m).encode();
        assert_eq!(f[2], 99);
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::MinionRestTarget(d) => assert_eq!(d, m),
            other => panic!("expected 99, got {:?}", other.msg_id()),
        }
    }

    /// `115 MinionAttackTargetUpdate` (`NetMessage.cs:1387-1390`): byte
    /// player + (short) target (-1 = none). Both directions
    /// (`MessageBuffer.cs:3678-3691`).
    #[test]
    fn w4_g50_minion_attack_target_round_trips() {
        let m = MinionAttackTarget {
            player_id: 3,
            npc: -1,
        };
        let mut body = vec![3u8];
        body.extend_from_slice(&(-1i16).to_le_bytes());
        let c = C2s::MinionAttackTarget(m).encode();
        assert_eq!(c[2], 115);
        assert_eq!(&c[3..], &body);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::MinionAttackTarget(d) => assert_eq!(d, m),
            other => panic!("expected 115, got {:?}", other.msg_id()),
        }
        let f = S2c::MinionAttackTarget(m).encode();
        assert_eq!(f[2], 115);
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::MinionAttackTarget(d) => assert_eq!(d, m),
            other => panic!("expected 115, got {:?}", other.msg_id()),
        }
    }

    /// `100 TeleportNPCThroughPortal` (`NetMessage.cs:1391-1400`): ushort
    /// npc, short color, dest Vector2, live-velocity Vector2. Host→client
    /// only (`MessageBuffer.cs:3692-3705`).
    #[test]
    fn w4_g50_npc_portal_teleport_round_trips() {
        let p = NpcPortalTeleport {
            npc: 42,
            color_index: 3,
            x: 900.5,
            y: 1200.25,
            velocity_x: -2.0,
            velocity_y: 4.5,
        };
        let f = S2c::NpcPortalTeleport(p).encode();
        assert_eq!(f[2], 100);
        let mut body = Vec::new();
        body.extend_from_slice(&42u16.to_le_bytes());
        body.extend_from_slice(&3i16.to_le_bytes());
        body.extend_from_slice(&900.5f32.to_le_bytes());
        body.extend_from_slice(&1200.25f32.to_le_bytes());
        body.extend_from_slice(&(-2.0f32).to_le_bytes());
        body.extend_from_slice(&4.5f32.to_le_bytes());
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::NpcPortalTeleport(d) => assert_eq!(d, p),
            other => panic!("expected 100, got {:?}", other.msg_id()),
        }
    }

    /// `101 UpdateTowerShieldStrengths` (`NetMessage.cs:1401-1406`): the
    /// four ushorts in written order Solar/Vortex/Nebula/Stardust. The
    /// codec carries the RAW values — the 0..100 clamp is the apply arm's
    /// job (`MessageBuffer.cs:3706-3746`).
    #[test]
    fn w4_g50_tower_shields_round_trips() {
        let t = TowerShields {
            solar: 100,
            vortex: 55,
            nebula: 0,
            stardust: 65535, // over the max — the apply clamps it
        };
        let f = S2c::TowerShields(t).encode();
        assert_eq!(f[2], 101);
        let mut body = Vec::new();
        for v in [100u16, 55, 0, 65535] {
            body.extend_from_slice(&v.to_le_bytes());
        }
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::TowerShields(d) => assert_eq!(d, t),
            other => panic!("expected 101, got {:?}", other.msg_id()),
        }
    }

    /// `102 NebulaLevelupRequest` (`NetMessage.cs:1407-1412`): byte picker,
    /// ushort buffType, the picker-centre floats. Both directions — the
    /// host forces the id and relays (`MessageBuffer.cs:3747-3803`).
    #[test]
    fn w4_g50_nebula_levelup_request_round_trips() {
        let n = NebulaLevelupRequest {
            player_id: 2,
            buff_type: 173,
            x: 320.5,
            y: 640.25,
        };
        let mut body = vec![2u8];
        body.extend_from_slice(&173u16.to_le_bytes());
        body.extend_from_slice(&320.5f32.to_le_bytes());
        body.extend_from_slice(&640.25f32.to_le_bytes());
        let c = C2s::NebulaLevelupRequest(n).encode();
        assert_eq!(c[2], 102);
        assert_eq!(&c[3..], &body);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::NebulaLevelupRequest(d) => assert_eq!(d, n),
            other => panic!("expected 102, got {:?}", other.msg_id()),
        }
        let f = S2c::NebulaLevelupRequest(n).encode();
        assert_eq!(f[2], 102);
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::NebulaLevelupRequest(d) => assert_eq!(d, n),
            other => panic!("expected 102, got {:?}", other.msg_id()),
        }
    }

    /// `103 MoonlordHorror` (`NetMessage.cs:1413-1416`): the two raw ints,
    /// MaxMoonLordCountdown first. Host→client only
    /// (`MessageBuffer.cs:3804-3810`).
    #[test]
    fn w4_g50_moonlord_countdown_round_trips() {
        let m = MoonlordCountdown {
            max: 3600,
            countdown: 1800,
        };
        let f = S2c::MoonlordCountdown(m).encode();
        assert_eq!(f[2], 103);
        let mut body = Vec::new();
        body.extend_from_slice(&3600i32.to_le_bytes());
        body.extend_from_slice(&1800i32.to_le_bytes());
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::MoonlordCountdown(d) => assert_eq!(d, m),
            other => panic!("expected 103, got {:?}", other.msg_id()),
        }
    }

    /// `104 ShopOverride` — the C# **writer** shape (`NetMessage.cs:1417-1424`):
    /// byte slot, short type, float stack (`:1420`, `(short)stack < 0 -> 0f`),
    /// byte prefix, int value, the buyOnce BitsByte = 13 body bytes. The C#
    /// reader reads a short stack (`MessageBuffer.cs:3817`, 11 body bytes);
    /// the decoder accepts both shapes by remaining length.
    /// Host→client only (`MessageBuffer.cs:3811-3831`).
    #[test]
    fn w4_g50_shop_override_round_trips() {
        let s = ShopOverride {
            slot: 3,
            kind: 88,
            stack: 5,
            prefix: 81,
            value: 40000,
            buy_once: true,
        };
        let f = S2c::ShopOverride(s).encode();
        assert_eq!(f[2], 104);
        let mut body = vec![3u8];
        body.extend_from_slice(&88i16.to_le_bytes());
        body.extend_from_slice(&5.0f32.to_le_bytes());
        body.push(81);
        body.extend_from_slice(&40000i32.to_le_bytes());
        body.push(1); // buyOnce bit 0
        assert_eq!(&f[3..], &body);
        assert_eq!(f.len(), 3 + 13);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::ShopOverride(d) => assert_eq!(d, s),
            other => panic!("expected 104, got {:?}", other.msg_id()),
        }
        // The writer floors a negative stack at 0 (`(short)number3 < 0 -> 0f`).
        let neg = ShopOverride { stack: -3, ..s };
        let f = S2c::ShopOverride(neg).encode();
        // slot @3, kind @4..6, float stack @6..10.
        assert_eq!(&f[6..10], &0.0f32.to_le_bytes());
        // A vanilla reader-shape frame (11 body bytes, short stack) still
        // decodes (and maps onto the writer shape).
        let reader_body = {
            let mut b = vec![3u8];
            b.extend_from_slice(&88i16.to_le_bytes());
            b.extend_from_slice(&5i16.to_le_bytes());
            b.push(81);
            b.extend_from_slice(&40000i32.to_le_bytes());
            b.push(1);
            b
        };
        assert_eq!(reader_body.len(), 11);
        let mut r = NetReader::new(&reader_body);
        match S2c::decode(104, &mut r).expect("reader-shape decode") {
            S2c::ShopOverride(d) => assert_eq!(d, s),
            other => panic!("expected 104, got {:?}", other.msg_id()),
        }
        assert_eq!(r.remaining(), 0);
    }

    /// The C# **writer** writes `104` as 13 body bytes: the stack is a float —
    /// `writer.Write(((short)number3 < 0) ? 0f : number3);` (`NetMessage.cs:1420`)
    /// — while the C# **reader** reads `reader.ReadInt16()`
    /// (`MessageBuffer.cs:3817`), 11 body bytes. The two arms disagree in
    /// 1.4.6.2; the port encoder emits the writer's 13-byte form (AUDIT
    /// 18/a18-086 / a18-223) and the decoder accepts both shapes.
    #[test]
    fn w4_g50_shop_override_csharp_writer_shape_is_thirteen_bytes() {
        // The writer arm, byte for byte: slot, short type, FLOAT stack,
        // prefix, int value, buyOnce (`NetMessage.cs:1417-1424`).
        let mut writer_body = vec![3u8];
        writer_body.extend_from_slice(&88i16.to_le_bytes());
        writer_body.extend_from_slice(&5.0f32.to_le_bytes()); // writer.Write(number3)
        writer_body.push(81);
        writer_body.extend_from_slice(&40000i32.to_le_bytes());
        writer_body.push(1);
        assert_eq!(writer_body.len(), 13);
        // Negative stack: `(short)number3 < 0 ? 0f : number3` writes float 0.
        let neg = if (-3i16) < 0 { 0.0f32 } else { -3.0 };
        assert_eq!(neg.to_bits(), 0f32.to_bits());
        // The port encoder emits the writer's 13-byte shape, byte for byte.
        let s = ShopOverride {
            slot: 3,
            kind: 88,
            stack: 5,
            prefix: 81,
            value: 40000,
            buy_once: true,
        };
        let f = S2c::ShopOverride(s).encode();
        assert_eq!(f.len(), 3 + 13);
        assert_eq!(&f[3..], &writer_body[..]);
        // Decoding the writer's 13 bytes recovers the fields with no tail.
        let mut r = NetReader::new(&writer_body);
        match S2c::decode(104, &mut r).expect("the writer shape decodes") {
            S2c::ShopOverride(d) => assert_eq!(d, s),
            other => panic!("expected 104, got {:?}", other.msg_id()),
        }
        assert_eq!(r.remaining(), 0, "the writer shape consumes all 13 bytes");
    }

    /// `105 GemLockToggle` (`NetMessage.cs:1425-1429`): short x, short y,
    /// bool on. Client→host only (`MessageBuffer.cs:3832-3840`).
    #[test]
    fn w4_g50_gem_lock_toggle_round_trips() {
        let g = GemLockToggle {
            x: 120,
            y: 340,
            on: true,
        };
        let c = C2s::GemLockToggle(g).encode();
        assert_eq!(c[2], 105);
        let mut body = Vec::new();
        body.extend_from_slice(&120i16.to_le_bytes());
        body.extend_from_slice(&340i16.to_le_bytes());
        body.push(1);
        assert_eq!(&c[3..], &body);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::GemLockToggle(d) => assert_eq!(d, g),
            other => panic!("expected 105, got {:?}", other.msg_id()),
        }
    }

    /// `106 PoofOfSmoke` (`NetMessage.cs:1430-1432`): one uint — the
    /// HalfVector2 PackedValue (x low 16, y high 16). Host→client only
    /// (`MessageBuffer.cs:3841-3850`).
    #[test]
    fn w4_g50_poof_of_smoke_round_trips() {
        let packed = pack_half_vector2(123.5, -67.25);
        let p = PoofOfSmoke { packed };
        let f = S2c::PoofOfSmoke(p).encode();
        assert_eq!(f[2], 106);
        assert_eq!(&f[3..], &packed.to_le_bytes());
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::PoofOfSmoke(d) => assert_eq!(d, p),
            other => panic!("expected 106, got {:?}", other.msg_id()),
        }
        // The half-float round trip keeps the packed bits exact.
        let (x, y) = unpack_half_vector2(packed);
        assert_eq!(pack_half_vector2(x, y), packed);
        // The known half-float pins: 1.0 = 0x3C00, -2.0 = 0xC000.
        assert_eq!(half_pack(1.0), 0x3C00);
        assert_eq!(half_pack(-2.0), 0xC000);
        assert_eq!(half_unpack(0x3C00), 1.0);
        assert_eq!(half_unpack(0xC000), -2.0);
    }

    /// `107 SmartTextMessage` (`NetMessage.cs:775-781`): the three RGB
    /// bytes, the NetworkText, the short width limit. Host→client only
    /// (`MessageBuffer.cs:3851-3859`).
    #[test]
    fn w4_g50_smart_text_round_trips() {
        let t = SmartText {
            color: Rgb(255, 200, 150),
            text: NetText::literal("A wave is approaching..."),
            width_limit: 400,
        };
        let f = S2c::SmartText(t.clone()).encode();
        assert_eq!(f[2], 107);
        let mut body = vec![255u8, 200, 150];
        body.push(0); // NetworkText literal mode
        body.push(24); // the 7-bit length
        body.extend_from_slice(b"A wave is approaching...");
        body.extend_from_slice(&400i16.to_le_bytes());
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::SmartText(d) => assert_eq!(d, t),
            other => panic!("expected 107, got {:?}", other.msg_id()),
        }
    }

    /// `108 WiredCannonShot` (`NetMessage.cs:1433-1441`): short damage,
    /// float knockback, short x/y/angle/ammo, byte owner. Host→client only,
    /// addressed to the owner (`MessageBuffer.cs:3860-3875`).
    #[test]
    fn w4_g50_wired_cannon_shot_round_trips() {
        let c = WiredCannonShot {
            damage: 300,
            knockback: 8.0,
            x: 120,
            y: 340,
            angle: 4,
            ammo: 4,
            owner: 2,
        };
        let f = S2c::WiredCannonShot(c).encode();
        assert_eq!(f[2], 108);
        let mut body = Vec::new();
        body.extend_from_slice(&300i16.to_le_bytes());
        body.extend_from_slice(&8.0f32.to_le_bytes());
        body.extend_from_slice(&120i16.to_le_bytes());
        body.extend_from_slice(&340i16.to_le_bytes());
        body.extend_from_slice(&4i16.to_le_bytes());
        body.extend_from_slice(&4i16.to_le_bytes());
        body.push(2);
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::WiredCannonShot(d) => assert_eq!(d, c),
            other => panic!("expected 108, got {:?}", other.msg_id()),
        }
    }

    /// `109 MassWireOperation` (`NetMessage.cs:1442-1448`): four shorts
    /// (start x/y, end x/y) + the byte tool mode. Client→host only
    /// (`MessageBuffer.cs:3876-3890`).
    #[test]
    fn w4_g50_mass_wire_operation_round_trips() {
        let m = MassWireOperation {
            start_x: 10,
            start_y: 20,
            end_x: 30,
            end_y: 40,
            tool_mode: 0x21, // Red | Cutter
        };
        let c = C2s::MassWireOperation(m).encode();
        assert_eq!(c[2], 109);
        let mut body = Vec::new();
        for v in [10i16, 20, 30, 40] {
            body.extend_from_slice(&v.to_le_bytes());
        }
        body.push(0x21);
        assert_eq!(&c[3..], &body);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::MassWireOperation(d) => assert_eq!(d, m),
            other => panic!("expected 109, got {:?}", other.msg_id()),
        }
    }

    /// `110 MassWireOperationPay` (`NetMessage.cs:1449-1453`): short item
    /// type, short count, byte player. Host→client only, addressed to the
    /// billed player (`MessageBuffer.cs:3891-3910`).
    #[test]
    fn w4_g50_mass_wire_operation_pay_round_trips() {
        let p = MassWireOperationPay {
            item_type: 530, // Wire
            count: 12,
            player: 2,
        };
        let f = S2c::MassWireOperationPay(p).encode();
        assert_eq!(f[2], 110);
        let mut body = Vec::new();
        body.extend_from_slice(&530i16.to_le_bytes());
        body.extend_from_slice(&12i16.to_le_bytes());
        body.push(2);
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::MassWireOperationPay(d) => assert_eq!(d, p),
            other => panic!("expected 110, got {:?}", other.msg_id()),
        }
    }

    /// `111 ToggleParty` (`BirthdayParty.cs:154`): no body — a bare 3-byte
    /// frame. Client→host only (`MessageBuffer.cs:3911-3916`).
    #[test]
    fn w4_g50_toggle_party_is_a_bare_frame() {
        let c = C2s::ToggleParty.encode();
        assert_eq!(c[2], 111);
        assert_eq!(c.len(), 3, "id 111 has no body");
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::ToggleParty => {}
            other => panic!("expected 111, got {:?}", other.msg_id()),
        }
    }

    /// `112 SpecialFX` (`NetMessage.cs:1454-1461`): byte effect, int x/y,
    /// byte b4, short s5, byte b6. Host→client only
    /// (`MessageBuffer.cs:3917-3942`).
    #[test]
    fn w4_g50_special_fx_round_trips() {
        let f = SpecialFx {
            effect: 1,
            x: 120,
            y: 340,
            b4: 5,
            s5: 1278,
            b6: 1,
        };
        let frame = S2c::SpecialFx(f).encode();
        assert_eq!(frame[2], 112);
        let mut body = vec![1u8];
        body.extend_from_slice(&120i32.to_le_bytes());
        body.extend_from_slice(&340i32.to_le_bytes());
        body.push(5);
        body.extend_from_slice(&1278i16.to_le_bytes());
        body.push(1);
        assert_eq!(&frame[3..], &body);
        match S2c::decode(frame[2], &mut NetReader::new(&frame[3..])).expect("decode") {
            S2c::SpecialFx(d) => assert_eq!(d, f),
            other => panic!("expected 112, got {:?}", other.msg_id()),
        }
    }

    /// `113 CrystalInvasionStart` (`NetMessage.cs:1462-1465`): short x,
    /// short y. Client→host only (`MessageBuffer.cs:3943-3956`).
    #[test]
    fn w4_g50_crystal_invasion_start_round_trips() {
        let c = CrystalInvasionStart { x: 120, y: 340 };
        let frame = C2s::CrystalInvasionStart(c).encode();
        assert_eq!(frame[2], 113);
        let mut body = Vec::new();
        body.extend_from_slice(&120i16.to_le_bytes());
        body.extend_from_slice(&340i16.to_le_bytes());
        assert_eq!(&frame[3..], &body);
        match C2s::decode(frame[2], &mut NetReader::new(&frame[3..])).expect("decode") {
            C2s::CrystalInvasionStart(d) => assert_eq!(d, c),
            other => panic!("expected 113, got {:?}", other.msg_id()),
        }
    }

    /// `114 CrystalInvasionWipeAllTheThingsss` (`DD2Event.cs:636`): no body
    /// — a bare 3-byte frame. Host→client only (`MessageBuffer.cs:3957-3962`).
    #[test]
    fn w4_g50_crystal_invasion_wipe_is_a_bare_frame() {
        let f = S2c::CrystalInvasionWipe.encode();
        assert_eq!(f[2], 114);
        assert_eq!(f.len(), 3, "id 114 has no body");
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::CrystalInvasionWipe => {}
            other => panic!("expected 114, got {:?}", other.msg_id()),
        }
    }

    /// `116 CrystalInvasionSendWaitTime` (`NetMessage.cs:1466-1468`): one
    /// raw int. Host→client only (`MessageBuffer.cs:3963-3968`).
    #[test]
    fn w4_g50_crystal_invasion_wait_round_trips() {
        let t = CrystalInvasionWait { time_left: 1800 };
        let f = S2c::CrystalInvasionWait(t).encode();
        assert_eq!(f[2], 116);
        assert_eq!(&f[3..], &1800i32.to_le_bytes());
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::CrystalInvasionWait(d) => assert_eq!(d, t),
            other => panic!("expected 116, got {:?}", other.msg_id()),
        }
    }

    /// `117 PlayerHurtV2` (`NetMessage.cs:1469-1476`): byte player, the
    /// death reason, short damage, byte (dir+1), the crit/pvp/dodgeable
    /// BitsByte, sbyte cooldown. Both directions (`MessageBuffer.cs:3969-3989`).
    #[test]
    fn w4_g50_player_hurt_v2_round_trips() {
        let h = PlayerHurtV2 {
            player_id: 2,
            reason: PlayerDeathReason {
                source_npc_index: 5,
                ..Default::default()
            },
            damage: 35,
            hit_direction: -1,
            crit: true,
            pvp: false,
            dodgeable: false,
            cooldown_counter: 0,
        };
        let c = C2s::PlayerHurtV2(h.clone()).encode();
        assert_eq!(c[2], 117);
        // byte id, the reason flag byte (bit 1 = npc index), the short 5,
        // short damage, byte (dir+1)=0, BitsByte crit=1, sbyte cooldown.
        let mut body = vec![2u8, 0x02];
        body.extend_from_slice(&5i16.to_le_bytes());
        body.extend_from_slice(&35i16.to_le_bytes());
        body.push(0); // -1 + 1
        body.push(0x01); // crit bit 0
        body.push(0); // cooldown sbyte
        assert_eq!(&c[3..], &body);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::PlayerHurtV2(d) => assert_eq!(d, h),
            other => panic!("expected 117, got {:?}", other.msg_id()),
        }
        let f = S2c::PlayerHurtV2(h.clone()).encode();
        assert_eq!(f[2], 117);
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::PlayerHurtV2(d) => assert_eq!(d, h),
            other => panic!("expected 117, got {:?}", other.msg_id()),
        }
    }

    /// `118 PlayerDeathV2` (`NetMessage.cs:1477-1483`): byte player, the
    /// death reason, short damage, byte (dir+1), the pvp BitsByte — no crit
    /// bit, no cooldown sbyte. Both directions (`MessageBuffer.cs:3990-4007`).
    #[test]
    fn w4_g50_player_death_v2_round_trips() {
        let d = PlayerDeathV2 {
            player_id: 3,
            reason: PlayerDeathReason {
                source_other_index: 255, // LegacyDefault
                ..Default::default()
            },
            damage: 999,
            hit_direction: 1,
            pvp: true,
        };
        let c = C2s::PlayerDeathV2(d.clone()).encode();
        assert_eq!(c[2], 118);
        // byte id, reason flag (bit 3 = other index), byte 255, short damage,
        // byte (dir+1)=2, BitsByte pvp=1.
        let mut body = vec![3u8, 0x08, 255];
        body.extend_from_slice(&999i16.to_le_bytes());
        body.push(2); // 1 + 1
        body.push(0x01); // pvp bit 0
        assert_eq!(&c[3..], &body);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::PlayerDeathV2(back) => assert_eq!(back, d),
            other => panic!("expected 118, got {:?}", other.msg_id()),
        }
        let f = S2c::PlayerDeathV2(d.clone()).encode();
        assert_eq!(f[2], 118);
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::PlayerDeathV2(back) => assert_eq!(back, d),
            other => panic!("expected 118, got {:?}", other.msg_id()),
        }
    }

    /// The `117`/`118` direction byte is `ReadByte() - 1` as an `int` in the
    /// C# (`MessageBuffer.cs:3976` for 117, `:3999` for 118): a byte >= 129
    /// keeps its value (200 → 199), unlike an `i8` wrap (-57) (AUDIT
    /// 18/a18-206).
    #[test]
    fn player_hurt_and_death_v2_decode_direction_as_csharp_int() {
        let mut body = vec![1, 0];
        body.extend_from_slice(&5i16.to_le_bytes());
        body.push(200); // direction byte
        body.push(0); // bits
        body.push(0); // cooldown sbyte
        match C2s::decode(117, &mut NetReader::new(&body)).expect("117") {
            C2s::PlayerHurtV2(h) => {
                assert_eq!(h.hit_direction, 199, "200 - 1 = 199");
                // Re-encode: player + reason flag + damage + dir at body[4].
                assert_eq!(C2s::PlayerHurtV2(h).encode()[3 + 4], 200);
            }
            other => panic!("expected 117, got {:?}", other.msg_id()),
        }
        let mut body = vec![2, 0];
        body.extend_from_slice(&7i16.to_le_bytes());
        body.push(200);
        body.push(0);
        match S2c::decode(118, &mut NetReader::new(&body)).expect("118") {
            S2c::PlayerDeathV2(d) => assert_eq!(d.hit_direction, 199),
            other => panic!("expected 118, got {:?}", other.msg_id()),
        }
    }

    /// `120 Emoji` (`NetMessage.cs:1484-1487`): byte player, byte emote id.
    /// Client→host only (`MessageBuffer.cs:4008-4022`); the EmoteID.Count
    /// gate is the host arm's, not the codec's.
    #[test]
    fn w4_g50_emoji_round_trips() {
        let e = Emoji {
            player_id: 2,
            emote_id: 17,
        };
        let c = C2s::Emoji(e).encode();
        assert_eq!(c[2], 120);
        assert_eq!(&c[3..], &[2u8, 17]);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::Emoji(d) => assert_eq!(d, e),
            other => panic!("expected 120, got {:?}", other.msg_id()),
        }
        // An out-of-range id still round-trips (the gate is the host's).
        let over = Emoji {
            player_id: 0,
            emote_id: 255,
        };
        let c = C2s::Emoji(over).encode();
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::Emoji(d) => assert_eq!(d, over),
            other => panic!("expected 120, got {:?}", other.msg_id()),
        }
    }

    /// `83 Unused83` (`MessageID.cs:179-180`, `[Old]`): no body — a bare
    /// 3-byte frame; the reader's ignore group (`MessageBuffer.cs:4483-4490`).
    #[test]
    fn w4_g50_unused_83_is_a_bare_no_op_frame() {
        let f = S2c::Unused83.encode();
        assert_eq!(f[2], 83);
        assert_eq!(f.len(), 3, "id 83 has no body");
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::Unused83 => {}
            other => panic!("expected 83, got {:?}", other.msg_id()),
        }
    }

    /// `93 SocialHandshake` (`MessageID.cs:200`): no body — a bare 3-byte
    /// frame; the reader's ignore group (`MessageBuffer.cs:4643-4650`).
    #[test]
    fn w4_g50_social_handshake_is_a_bare_no_op_frame() {
        let f = S2c::SocialHandshake.encode();
        assert_eq!(f[2], 93);
        assert_eq!(f.len(), 3, "id 93 has no body");
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::SocialHandshake => {}
            other => panic!("expected 93, got {:?}", other.msg_id()),
        }
    }

    /// `165 CustomServerAck` (`NetMessage.cs:1712-1713`,
    /// `MessageBuffer.cs:4585-4593`): the 7-bit ack body; `C2s` is the
    /// client's echo, `S2c` the host frame.
    #[test]
    fn w4_g50_custom_server_ack_round_trips() {
        let f = S2c::CustomServerAck { ack: 300 }.encode();
        assert_eq!(f[2], 165);
        assert_eq!(&f[3..], &[0xAC, 0x02], "Write7BitEncodedInt(300)");
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::CustomServerAck { ack } => assert_eq!(ack, 300),
            other => panic!("expected 165, got {:?}", other.msg_id()),
        }
        let c = C2s::CustomServerAck { ack: 300 }.encode();
        assert_eq!(c[2], 165);
        assert_eq!(&c[3..], &f[3..]);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::CustomServerAck { ack } => assert_eq!(ack, 300),
            other => panic!("expected 165, got {:?}", other.msg_id()),
        }
    }

    /// `85 QuickStackChests` (`NetMessage.cs:1205-1215`): the client leg is
    /// int count + short slot ids + byte smartStack; the host leg is int
    /// count + ushort chest indices. Both round-trip byte-verbatim.
    #[test]
    fn w4_g50_quick_stack_chests_round_trips() {
        // The client ask: two slots, smartStack on.
        let q = QuickStackRequest {
            slots: vec![10, 55],
            smart_stack: true,
        };
        let c = C2s::QuickStackRequest(q.clone()).encode();
        assert_eq!(c[2], 85);
        let mut body = Vec::new();
        body.extend_from_slice(&2i32.to_le_bytes());
        body.extend_from_slice(&10i16.to_le_bytes());
        body.extend_from_slice(&55i16.to_le_bytes());
        body.push(1);
        assert_eq!(&c[3..], &body);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::QuickStackRequest(d) => assert_eq!(d, q),
            other => panic!("expected 85, got {:?}", other.msg_id()),
        }
        // The host answer: two blocked chests.
        let b = QuickStackBlocked {
            chests: vec![3, 7],
        };
        let f = S2c::QuickStackBlocked(b.clone()).encode();
        assert_eq!(f[2], 85);
        let mut body = Vec::new();
        body.extend_from_slice(&2i32.to_le_bytes());
        body.extend_from_slice(&3u16.to_le_bytes());
        body.extend_from_slice(&7u16.to_le_bytes());
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::QuickStackBlocked(d) => assert_eq!(d, b),
            other => panic!("expected 85, got {:?}", other.msg_id()),
        }
        // `QuickStacking.cs:204,314-315`: the scratch array is 400 slots;
        // a 401-slot request throws there and the frame is dropped
        // (`NetMessage.cs:2676-2679`) — never decoded (AUDIT 18/a18-231).
        let mut over = 401i32.to_le_bytes().to_vec();
        for i in 0..401i16 {
            over.extend_from_slice(&i.to_le_bytes());
        }
        over.push(0);
        assert!(C2s::decode(85, &mut NetReader::new(&over)).is_none());
        // The 400-slot boundary itself is accepted.
        let mut fits = 400i32.to_le_bytes().to_vec();
        for i in 0..400i16 {
            fits.extend_from_slice(&i.to_le_bytes());
        }
        fits.push(0);
        match C2s::decode(85, &mut NetReader::new(&fits)).expect("400 slots decode") {
            C2s::QuickStackRequest(d) => {
                assert_eq!(d.slots.len(), 400);
                assert_eq!(d.slots[399], 399);
            }
            other => panic!("expected 85, got {:?}", other.msg_id()),
        }
        // An empty list round-trips (count 0, no tail).
        let empty = QuickStackBlocked { chests: vec![] };
        let f = S2c::QuickStackBlocked(empty.clone()).encode();
        assert_eq!(f.len(), 3 + 4);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::QuickStackBlocked(d) => assert_eq!(d, empty),
            other => panic!("expected 85, got {:?}", other.msg_id()),
        }
    }

    /// `MessageBuffer.cs:2659-2674` writes into `NPC.buffType[20]`
    /// (`NPC.cs:6205`): `NPC.maxBuffs = 20` pairs decode; a 21st pair throws
    /// there and drops the frame, never truncates it (AUDIT 18/a18-204).
    #[test]
    fn npc_buffs_decode_caps_at_npc_max_buffs() {
        use crate::npc_buffs::NPC_MAX_BUFFS;
        let frame = |pairs: usize| {
            let mut body = 9i16.to_le_bytes().to_vec();
            for i in 0..pairs {
                body.extend_from_slice(&((i + 1) as u16).to_le_bytes());
                body.extend_from_slice(&300u16.to_le_bytes());
            }
            body.extend_from_slice(&0u16.to_le_bytes());
            body
        };
        match S2c::decode(id::NPC_BUFFS, &mut NetReader::new(&frame(NPC_MAX_BUFFS)))
            .expect("20 pairs decode")
        {
            S2c::NpcBuffs(b) => {
                assert_eq!(b.npc, 9);
                assert_eq!(b.buffs.len(), NPC_MAX_BUFFS);
                assert_eq!(b.buffs[0], (1, 300));
                assert_eq!(b.buffs[NPC_MAX_BUFFS - 1], (20, 300));
            }
            other => panic!("expected 54, got {:?}", other.msg_id()),
        }
        assert!(
            S2c::decode(id::NPC_BUFFS, &mut NetReader::new(&frame(NPC_MAX_BUFFS + 1))).is_none(),
            "21 pairs throw in C# and drop the frame"
        );
    }

    /// `94 DevCommands` (`NetMessage.cs:1327-1332`): string command, int
    /// number, float number2, float number3. Both directions — the reader
    /// consumes all four fields before the enableDebugCommands gate
    /// (`MessageBuffer.cs:3465-3472`).
    #[test]
    fn w4_g50_dev_commands_round_trips() {
        let d = DevCommands {
            command: "/setserverping".into(),
            number: 0,
            number2: 120.0,
            number3: 0.0,
        };
        let c = C2s::DevCommands(d.clone()).encode();
        assert_eq!(c[2], 94);
        let mut body = Vec::new();
        body.push(14); // the 7-bit length of "/setserverping"
        body.extend_from_slice(b"/setserverping");
        body.extend_from_slice(&0i32.to_le_bytes());
        body.extend_from_slice(&120.0f32.to_le_bytes());
        body.extend_from_slice(&0.0f32.to_le_bytes());
        assert_eq!(&c[3..], &body);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::DevCommands(back) => assert_eq!(back, d),
            other => panic!("expected 94, got {:?}", other.msg_id()),
        }
        let f = S2c::DevCommands(d.clone()).encode();
        assert_eq!(f[2], 94);
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::DevCommands(back) => assert_eq!(back, d),
            other => panic!("expected 94, got {:?}", other.msg_id()),
        }
    }

    /// W4-g51: the `125 SyncTilePicking` body byte-pins the writer order
    /// (`NetMessage.cs:1539-1544`: byte player, short x, short y, byte
    /// damage) and round-trips both directions.
    #[test]
    fn w4_g51_tile_picking_round_trips() {
        let p = TilePicking {
            player_id: 3,
            x: 120,
            y: -45,
            damage: 37,
        };
        let mut body = vec![3u8];
        body.extend_from_slice(&120i16.to_le_bytes());
        body.extend_from_slice(&(-45i16).to_le_bytes());
        body.push(37);
        let c = C2s::TilePicking(p).encode();
        assert_eq!(c[2], 125);
        assert_eq!(&c[3..], &body);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::TilePicking(d) => assert_eq!(d, p),
            other => panic!("expected 125, got {:?}", other.msg_id()),
        }
        let f = S2c::TilePicking(p).encode();
        assert_eq!(f[2], 125);
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::TilePicking(d) => assert_eq!(d, p),
            other => panic!("expected 125, got {:?}", other.msg_id()),
        }
    }

    /// W4-g51: the `127 RemoveRevengeMarker` body is one raw (int) UniqueID
    /// (`NetMessage.cs:1518-1520`); S2c-only.
    #[test]
    fn w4_g51_remove_revenge_marker_round_trips() {
        let f = S2c::RemoveRevengeMarker(RemoveRevengeMarker { unique_id: -7 }).encode();
        assert_eq!(f[2], 127);
        assert_eq!(&f[3..], &(-7i32).to_le_bytes());
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::RemoveRevengeMarker(d) => assert_eq!(d.unique_id, -7),
            other => panic!("expected 127, got {:?}", other.msg_id()),
        }
    }

    /// W4-g51: the `128 LandGolfBallInCup` body byte-pins the writer's field
    /// order (`NetMessage.cs:1521-1527`: owner, x, y, hits, type — NOT the
    /// argument order) and round-trips both directions.
    #[test]
    fn w4_g51_golf_ball_in_cup_round_trips() {
        let g = GolfBallInCup {
            owner: 2,
            x: 300,
            y: 400,
            hits: 3,
            ball_type: 706,
        };
        let mut body = vec![2u8];
        body.extend_from_slice(&300u16.to_le_bytes());
        body.extend_from_slice(&400u16.to_le_bytes());
        body.extend_from_slice(&3u16.to_le_bytes());
        body.extend_from_slice(&706u16.to_le_bytes());
        let c = C2s::GolfBallInCup(g).encode();
        assert_eq!(c[2], 128);
        assert_eq!(&c[3..], &body);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::GolfBallInCup(d) => assert_eq!(d, g),
            other => panic!("expected 128, got {:?}", other.msg_id()),
        }
        let f = S2c::GolfBallInCup(g).encode();
        assert_eq!(f[2], 128);
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::GolfBallInCup(d) => assert_eq!(d, g),
            other => panic!("expected 128, got {:?}", other.msg_id()),
        }
    }

    /// W4-g51: the `130 FishOutNPC` body byte-pins the tile-coordinate order
    /// (`NetMessage.cs:1528-1532`: ushort x, ushort y, short type); C2s-only.
    #[test]
    fn w4_g51_fish_out_npc_round_trips() {
        let f = FishOutNpc {
            tile_x: 100,
            tile_y: 200,
            npc_type: 682,
        };
        let mut body = Vec::new();
        body.extend_from_slice(&100u16.to_le_bytes());
        body.extend_from_slice(&200u16.to_le_bytes());
        body.extend_from_slice(&682i16.to_le_bytes());
        let c = C2s::FishOutNpc(f).encode();
        assert_eq!(c[2], 130);
        assert_eq!(&c[3..], &body);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::FishOutNpc(d) => assert_eq!(d, f),
            other => panic!("expected 130, got {:?}", other.msg_id()),
        }
    }

    /// W4-g51: the `131 TamperWithNPC` body byte-pins the kind-1 tail
    /// (`NetMessage.cs:1533-1541`: ushort npc, byte kind, then int time +
    /// short fromWho ONLY when kind==1); S2c-only. The bare kind-0 body
    /// carries no tail.
    #[test]
    fn w4_g51_tamper_with_npc_round_trips() {
        let t = TamperWithNpc {
            npc: 7,
            kind: 1,
            immune: Some((20, -1)),
        };
        let mut body = Vec::new();
        body.extend_from_slice(&7u16.to_le_bytes());
        body.push(1);
        body.extend_from_slice(&20i32.to_le_bytes());
        body.extend_from_slice(&(-1i16).to_le_bytes());
        let f = S2c::TamperWithNpc(t).encode();
        assert_eq!(f[2], 131);
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::TamperWithNpc(d) => assert_eq!(d, t),
            other => panic!("expected 131, got {:?}", other.msg_id()),
        }
        // The bare kind-0 body: no tail.
        let bare = TamperWithNpc {
            npc: 7,
            kind: 0,
            immune: None,
        };
        let g = S2c::TamperWithNpc(bare).encode();
        assert_eq!(&g[3..], &[7, 0, 0]);
        match S2c::decode(g[2], &mut NetReader::new(&g[3..])).expect("decode") {
            S2c::TamperWithNpc(d) => assert_eq!(d, bare),
            other => panic!("expected 131, got {:?}", other.msg_id()),
        }
    }

    /// W4-g51: the `134 UpdatePlayerLuckFactors` body byte-pins the eight
    /// luck fields in writer order (`NetMessage.cs:1555-1567`) and
    /// round-trips both directions.
    #[test]
    fn w4_g51_update_player_luck_factors_round_trips() {
        let l = UpdatePlayerLuckFactors {
            player_id: 2,
            ladybug_luck_time_left: 3600,
            torch_luck: 0.25,
            luck_potion: 3,
            has_garden_gnome_nearby: true,
            broken_mirror_bad_luck: false,
            equipment_based_luck_bonus: 0.05,
            coin_luck: 1234.5,
            kite_luck_level: 2,
        };
        let mut body = vec![2u8];
        body.extend_from_slice(&3600i32.to_le_bytes());
        body.extend_from_slice(&0.25f32.to_le_bytes());
        body.push(3);
        body.push(1); // gnome true
        body.push(0); // mirror false
        body.extend_from_slice(&0.05f32.to_le_bytes());
        body.extend_from_slice(&1234.5f32.to_le_bytes());
        body.push(2);
        let c = C2s::UpdatePlayerLuckFactors(l).encode();
        assert_eq!(c[2], 134);
        assert_eq!(&c[3..], &body);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::UpdatePlayerLuckFactors(d) => assert_eq!(d, l),
            other => panic!("expected 134, got {:?}", other.msg_id()),
        }
        let f = S2c::UpdatePlayerLuckFactors(l).encode();
        assert_eq!(f[2], 134);
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::UpdatePlayerLuckFactors(d) => assert_eq!(d, l),
            other => panic!("expected 134, got {:?}", other.msg_id()),
        }
    }

    /// W4-g51: the `136 SyncCavernMonsterType` body byte-pins the 2×3 grid
    /// row-major (`NetMessage.cs:1572-1582`: six ushorts, outer i<2 inner
    /// j<3); S2c-only.
    #[test]
    fn w4_g51_cavern_monster_types_round_trips() {
        let c = CavernMonsterTypes {
            types: [[1, 2, 3], [4, 5, 6]],
        };
        let mut body = Vec::new();
        for row in &c.types {
            for ty in row {
                body.extend_from_slice(&ty.to_le_bytes());
            }
        }
        let f = S2c::CavernMonsterTypes(c).encode();
        assert_eq!(f[2], 136);
        assert_eq!(&f[3..], &body);
        assert_eq!(body.len(), 12, "six ushorts");
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::CavernMonsterTypes(d) => assert_eq!(d, c),
            other => panic!("expected 136, got {:?}", other.msg_id()),
        }
    }

    /// W4-g51: the `137 RequestNPCBuffRemoval` body byte-pins the slot+buff
    /// pair (`NetMessage.cs:1583-1586`: short npc, ushort buff); C2s-only.
    #[test]
    fn w4_g51_npc_buff_removal_request_round_trips() {
        let q = NpcBuffRemovalRequest {
            npc: 7,
            buff_type: 20,
        };
        let mut body = Vec::new();
        body.extend_from_slice(&7i16.to_le_bytes());
        body.extend_from_slice(&20u16.to_le_bytes());
        let c = C2s::NpcBuffRemovalRequest(q).encode();
        assert_eq!(c[2], 137);
        assert_eq!(&c[3..], &body);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::NpcBuffRemovalRequest(d) => assert_eq!(d, q),
            other => panic!("expected 137, got {:?}", other.msg_id()),
        }
    }

    /// W4-g51 f21 cross-check: the bodyless `129 FinishedConnecting` (S2c) and
    /// `138 ClientSyncedInventory` (C2s) are bare 3-byte frames; the deprecated
    /// `145`/`148` are census constants with no variant.
    #[test]
    fn w4_g51_f21_bodyless_and_deprecated_ids() {
        let f = S2c::FinishedConnecting.encode();
        assert_eq!(f.len(), 3);
        assert_eq!(f[2], 129);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::FinishedConnecting => {}
            other => panic!("expected 129, got {:?}", other.msg_id()),
        }
        let c = C2s::ClientSyncedInventory.encode();
        assert_eq!(c.len(), 3);
        assert_eq!(c[2], 138);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::ClientSyncedInventory => {}
            other => panic!("expected 138, got {:?}", other.msg_id()),
        }
        assert_eq!(id::SHIMMER_ITEMS_DEPRECATED, 145);
        assert_eq!(id::ITEM_ENEMY_LOCK_DEPRECATED, 148);
    }

    /// W4-g51 f21 cross-check: `139 CountsAsHost` byte-pins the player+bool
    /// pair (`NetMessage.cs:1587-1590`) and round-trips S2c.
    #[test]
    fn w4_g51_f21_counts_as_host_round_trips() {
        for flag in [false, true] {
            let c = CountsAsHost { player_id: 3, counts_as_host: flag };
            let f = S2c::CountsAsHost(c).encode();
            assert_eq!(f[2], 139);
            assert_eq!(&f[3..], &[3u8, u8::from(flag)]);
            match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
                S2c::CountsAsHost(d) => assert_eq!(d, c),
                other => panic!("expected 139, got {:?}", other.msg_id()),
            }
        }
    }

    /// W4-g51 f21 cross-check: `146 ShimmerAction`'s three shapes — kind 0
    /// Vector2, kind 1 Vector2+int, unknown kind no tail
    /// (`NetMessage.cs:1611-1623`).
    #[test]
    fn w4_g51_f21_shimmer_action_round_trips() {
        let fx = ShimmerAction::Effect { x: 100.5, y: -20.25 };
        let f = S2c::ShimmerAction(fx).encode();
        assert_eq!(f[2], 146);
        assert_eq!(f[3], 0);
        assert_eq!(f.len(), 3 + 1 + 8);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::ShimmerAction(d) => assert_eq!(d, fx),
            other => panic!("expected 146, got {:?}", other.msg_id()),
        }
        let coin = ShimmerAction::CoinLuck { x: 1.0, y: 2.0, amount: 10000 };
        let f = S2c::ShimmerAction(coin).encode();
        assert_eq!(f[3], 1);
        assert_eq!(f.len(), 3 + 1 + 8 + 4);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::ShimmerAction(d) => assert_eq!(d, coin),
            other => panic!("expected 146, got {:?}", other.msg_id()),
        }
        let f = S2c::ShimmerAction(ShimmerAction::Unknown(7)).encode();
        assert_eq!(f.len(), 3 + 1, "unknown kind: no tail");
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::ShimmerAction(d) => assert_eq!(d, ShimmerAction::Unknown(7)),
            other => panic!("expected 146, got {:?}", other.msg_id()),
        }
    }

    /// W4-g51 f21 cross-check: `152 ItemUseSound` is one player byte, both
    /// directions (`NetMessage.cs:1643-1645`).
    #[test]
    fn w4_g51_f21_item_use_sound_round_trips() {
        let c = C2s::ItemUseSound { player_id: 5 }.encode();
        assert_eq!(c[2], 152);
        assert_eq!(&c[3..], &[5u8]);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::ItemUseSound { player_id } => assert_eq!(player_id, 5),
            other => panic!("expected 152, got {:?}", other.msg_id()),
        }
        let f = S2c::ItemUseSound { player_id: 5 }.encode();
        assert_eq!(f[2], 152);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::ItemUseSound { player_id } => assert_eq!(player_id, 5),
            other => panic!("expected 152, got {:?}", other.msg_id()),
        }
    }

    /// W4-g51 f21 cross-check: `160 ItemPosition` byte-pins slot+Vector2 (no
    /// velocity, `NetMessage.cs:1666-1672`) and round-trips S2c.
    #[test]
    fn w4_g51_f21_item_position_round_trips() {
        let p = ItemPosition { slot: 399, x: 1234.5, y: -67.25 };
        let mut body = Vec::new();
        body.extend_from_slice(&399i16.to_le_bytes());
        body.extend_from_slice(&1234.5f32.to_le_bytes());
        body.extend_from_slice(&(-67.25f32).to_le_bytes());
        let f = S2c::ItemPosition(p).encode();
        assert_eq!(f[2], 160);
        assert_eq!(&f[3..], &body);
        assert_eq!(f.len(), 3 + 2 + 8, "no velocity");
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::ItemPosition(d) => assert_eq!(d, p),
            other => panic!("expected 160, got {:?}", other.msg_id()),
        }
    }

    /// W4-g51 f21 cross-check: `161 HostToken` is a plain string, C2s
    /// (`NetMessage.cs:1673-1675`); the empty token round-trips too.
    #[test]
    fn w4_g51_f21_host_token_round_trips() {
        for token in ["secret-host-token".to_string(), String::new()] {
            let c = C2s::HostToken(token.clone()).encode();
            assert_eq!(c[2], 161);
            match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
                C2s::HostToken(d) => assert_eq!(d, token),
                other => panic!("expected 161, got {:?}", other.msg_id()),
            }
        }
    }

    // ---- W4-g51 FINAL: the 8 BIG ids' codec witnesses (f21 lifts) ----
    // WRITTEN NOT RUN (code-only lane).

    /// The TryPlacing quadruplet (89/123/133/149) shares ONE body — f21's
    /// byte-equality pin: the four ids encode the SAME bytes for the same
    /// `TryPlacingItem` (`NetMessage.cs:1297-1306`/`:1479-1488`/`:1545-1554`/
    /// `:1629-1638`). The 89/123/133/149 readers are byte-identical too.
    #[test]
    fn w4_g51_try_placing_quadruplet_is_byte_equal() {
        let p = TryPlacingItem {
            x: 120,
            y: 240,
            kind: 29,
            prefix: 81,
            stack: 1,
        };
        let mut body = Vec::new();
        body.extend_from_slice(&120i16.to_le_bytes());
        body.extend_from_slice(&240i16.to_le_bytes());
        body.extend_from_slice(&29i16.to_le_bytes());
        body.push(81);
        body.extend_from_slice(&1i16.to_le_bytes());
        let frames = [
            C2s::ItemFrameTryPlacing(p).encode(),
            C2s::WeaponsRackTryPlacing(p).encode(),
            C2s::FoodPlatterTryPlacing(p).encode(),
            C2s::DeadCellsJarTryPlacing(p).encode(),
        ];
        let ids = [89u8, 123, 133, 149];
        for (f, id) in frames.iter().zip(ids) {
            assert_eq!(f[2], id);
            assert_eq!(&f[3..], &body, "id {id} shares the 89 body");
        }
        // Each reader decodes its own id back to the same body.
        assert!(matches!(
            C2s::decode(123, &mut NetReader::new(&body)).unwrap(),
            C2s::WeaponsRackTryPlacing(d) if d == p
        ));
        assert!(matches!(
            C2s::decode(133, &mut NetReader::new(&body)).unwrap(),
            C2s::FoodPlatterTryPlacing(d) if d == p
        ));
        assert!(matches!(
            C2s::decode(149, &mut NetReader::new(&body)).unwrap(),
            C2s::DeadCellsJarTryPlacing(d) if d == p
        ));
    }

    /// `121 TEDisplayDollDataSync`: the command-keyed tail — command 2 is
    /// the pose byte, commands 0/1/3 are the STACK-BEFORE-PREFIX slot triple
    /// (`TEDisplayDoll.cs:758-764`). The dummy fallback is byte-width-
    /// identical, so it decodes as the real shape (`DollSyncData::Dummy` is
    /// writer-side only). Both directions.
    #[test]
    fn w4_g51_display_doll_sync_round_trips() {
        // command 2 (pose): header + one pose byte.
        let pose = DisplayDollSync {
            player_id: 3,
            entity_id: 77,
            item_index: 0,
            command: 2,
            data: DollSyncData::Pose(5),
        };
        let f = C2s::DisplayDollSync(pose).encode();
        assert_eq!(f[2], 121);
        // byte player + int id + byte idx + byte cmd + byte pose = 8 bytes.
        assert_eq!(f.len(), 3 + 1 + 4 + 1 + 1 + 1);
        assert_eq!(f[3], 3);
        assert_eq!(&f[4..8], &77i32.to_le_bytes());
        assert_eq!(f[9], 2);
        assert_eq!(f[10], 5);
        match C2s::decode(f[2], &mut NetReader::new(&f[3..])).unwrap() {
            C2s::DisplayDollSync(d) => assert_eq!(d, pose),
            other => panic!("expected 121, got {:?}", other.msg_id()),
        }
        // command 0 (equip slot): the WriteItem order type+stack+prefix.
        let item = DisplayDollSync {
            player_id: 3,
            entity_id: 77,
            item_index: 4,
            command: 0,
            data: DollSyncData::Item(TeItem {
                kind: 100,
                prefix: 81,
                stack: 1,
            }),
        };
        let f = S2c::DisplayDollSync(item).encode();
        assert_eq!(f[2], 121);
        // header 7 + ushort type + ushort stack + byte prefix = 12 bytes.
        assert_eq!(f.len(), 3 + 7 + 5);
        assert_eq!(&f[10..12], &100u16.to_le_bytes());
        assert_eq!(&f[12..14], &1u16.to_le_bytes());
        assert_eq!(f[14], 81);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).unwrap() {
            S2c::DisplayDollSync(d) => assert_eq!(d, item),
            other => panic!("expected 121, got {:?}", other.msg_id()),
        }
        // The dummy fallback (command 0): int 0 + byte 0 — decodes as an
        // air slot (the byte widths match WriteItem).
        let dummy = DisplayDollSync {
            player_id: 0,
            entity_id: -1,
            item_index: 0,
            command: 0,
            data: DollSyncData::Dummy,
        };
        let f = C2s::DisplayDollSync(dummy).encode();
        assert_eq!(f.len(), 3 + 7 + 5);
        match C2s::decode(f[2], &mut NetReader::new(&f[3..])).unwrap() {
            C2s::DisplayDollSync(d) => {
                assert!(matches!(d.data, DollSyncData::Item(it) if it.is_air()));
            }
            other => panic!("expected 121, got {:?}", other.msg_id()),
        }
    }

    /// `122 RequestTileEntityInteraction`: int entityId + byte player; -1
    /// clears. Both directions (`NetMessage.cs:1475-1478`).
    #[test]
    fn w4_g51_te_interaction_round_trips() {
        for entity_id in [42i32, -1] {
            let t = TileEntityInteraction {
                entity_id,
                player_id: 2,
            };
            let mut body = Vec::new();
            body.extend_from_slice(&entity_id.to_le_bytes());
            body.push(2);
            let c = C2s::TileEntityInteraction(t).encode();
            assert_eq!(c[2], 122);
            assert_eq!(&c[3..], &body);
            match C2s::decode(c[2], &mut NetReader::new(&c[3..])).unwrap() {
                C2s::TileEntityInteraction(d) => assert_eq!(d, t),
                other => panic!("expected 122, got {:?}", other.msg_id()),
            }
            let f = S2c::TileEntityInteraction(t).encode();
            assert_eq!(f[2], 122);
            assert_eq!(&f[3..], &body);
            match S2c::decode(f[2], &mut NetReader::new(&f[3..])).unwrap() {
                S2c::TileEntityInteraction(d) => assert_eq!(d, t),
                other => panic!("expected 122, got {:?}", other.msg_id()),
            }
        }
    }

    /// `124 TEHatRackItemSync`: the +2 dye fold/unfold + the STACK-BEFORE-
    /// PREFIX WriteItem tail (`NetMessage.cs:1489-1508`,
    /// `MessageBuffer.cs:4005-4009`). Both directions.
    #[test]
    fn w4_g51_hat_rack_item_sync_round_trips_and_folds() {
        // wire slot 3 = dye slot 1 (the +2 fold).
        let h = HatRackItemSync {
            player_id: 1,
            entity_id: 9,
            wire_slot: 3,
            item: TeItem {
                kind: 3454,
                prefix: 0,
                stack: 1,
            },
        };
        assert!(h.is_dye());
        assert_eq!(h.slot_index(), 1);
        let f = C2s::HatRackItemSync(h).encode();
        assert_eq!(f[2], 124);
        // byte player + int id + byte slot + ushort type + ushort stack +
        // byte prefix = 1+4+1+5 = 11 bytes.
        assert_eq!(f.len(), 3 + 11);
        assert_eq!(f[3], 1);
        assert_eq!(&f[4..8], &9i32.to_le_bytes());
        assert_eq!(f[8], 3);
        assert_eq!(&f[9..11], &3454u16.to_le_bytes());
        assert_eq!(&f[11..13], &1u16.to_le_bytes());
        assert_eq!(f[13], 0);
        match C2s::decode(f[2], &mut NetReader::new(&f[3..])).unwrap() {
            C2s::HatRackItemSync(d) => assert_eq!(d, h),
            other => panic!("expected 124, got {:?}", other.msg_id()),
        }
        // wire slot 0 = item slot 0 (no fold).
        let item = HatRackItemSync {
            wire_slot: 0,
            ..h
        };
        assert!(!item.is_dye());
        assert_eq!(item.slot_index(), 0);
        let f = S2c::HatRackItemSync(item).encode();
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).unwrap() {
            S2c::HatRackItemSync(d) => assert_eq!(d, item),
            other => panic!("expected 124, got {:?}", other.msg_id()),
        }
    }

    /// `144 RequestQuestEffect` is bodyless (NO writer case, the host reads
    /// nothing — `MessageBuffer.cs:4304-4309`). C2s-only.
    #[test]
    fn w4_g51_request_quest_effect_is_bodyless() {
        let f = C2s::RequestQuestEffect.encode();
        assert_eq!(f.len(), 3, "the bare 3-byte frame");
        assert_eq!(f[2], 144);
        match C2s::decode(f[2], &mut NetReader::new(&f[3..])).unwrap() {
            C2s::RequestQuestEffect => {}
            other => panic!("expected 144, got {:?}", other.msg_id()),
        }
    }

    /// `156 TELeashedEntityAnchorPlaceItem`: three shorts x/y/itemType
    /// (`NetMessage.cs:1654-1658`). C2s-only.
    #[test]
    fn w4_g51_leashed_anchor_place_item_round_trips() {
        let p = LeashedAnchorPlaceItem {
            x: 50,
            y: 60,
            item_type: 3034,
        };
        let mut body = Vec::new();
        body.extend_from_slice(&50i16.to_le_bytes());
        body.extend_from_slice(&60i16.to_le_bytes());
        body.extend_from_slice(&3034i16.to_le_bytes());
        let f = C2s::LeashedAnchorPlaceItem(p).encode();
        assert_eq!(f[2], 156);
        assert_eq!(&f[3..], &body);
        match C2s::decode(f[2], &mut NetReader::new(&f[3..])).unwrap() {
            C2s::LeashedAnchorPlaceItem(d) => assert_eq!(d, p),
            other => panic!("expected 156, got {:?}", other.msg_id()),
        }
    }

    /// `86 TileEntitySharing`: int id + bool present + the networkSend
    /// record; the absent shape carries no record (`NetMessage.cs:1216-1225`,
    /// `MessageBuffer.cs:3278-3291`). S2c-only.
    #[test]
    fn w4_g51_tile_entity_sharing_round_trips() {
        // A live item-frame record: type 1 + x + y + the raw triple.
        let e = tr_core::tile_entities::TileEntity {
            id: 0,
            x: 10,
            y: 20,
            kind: tr_core::tile_entities::TeKind::ItemFrame,
            data: tr_core::tile_entities::TeData::Item(Some(tr_core::tile_entities::TeItem {
                kind: 29,
                prefix: 81,
                stack: 1,
            })),
        };
        let mut w = tr_core::binio::Writer::new();
        e.write_net(&mut w);
        let record = w.into_inner();
        let t = TileEntitySharing {
            id: 5,
            record: record.clone(),
        };
        let f = S2c::TileEntitySharing(t.clone()).encode();
        assert_eq!(f[2], 86);
        assert_eq!(&f[3..7], &5i32.to_le_bytes());
        assert_eq!(f[7], 1); // present
        assert_eq!(&f[8..], &record);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).unwrap() {
            S2c::TileEntitySharing(d) => assert_eq!(d, t),
            other => panic!("expected 86, got {:?}", other.msg_id()),
        }
        // The removal shape: present false, no record.
        let gone = TileEntitySharing {
            id: 5,
            record: Vec::new(),
        };
        let f = S2c::TileEntitySharing(gone.clone()).encode();
        assert_eq!(f.len(), 3 + 4 + 1);
        assert_eq!(f[7], 0);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).unwrap() {
            S2c::TileEntitySharing(d) => assert_eq!(d, gone),
            other => panic!("expected 86, got {:?}", other.msg_id()),
        }
    }


    // ---- S1-I-1 wave A: per-id round trips for the join bundle ----
    // Each test pins the frame's id byte, the exact C# body bytes
    // (`NetMessage.cs`'s writer arms) and the decode round trip.

    // ---- S1-I-1 NPC family, first half (d91): 23/24/27/28/29 ----


    /// `87 TileEntityPlacement`: short x + short y + byte type
    /// (`NetMessage.cs:1227-1231`). C2s-only.
    #[test]
    fn w4_g51_tile_entity_placement_round_trips() {
        let p = TileEntityPlacement {
            x: 10,
            y: 20,
            kind: 1,
        };
        let f = C2s::TileEntityPlacement(p).encode();
        assert_eq!(f[2], 87);
        assert_eq!(&f[3..5], &10i16.to_le_bytes());
        assert_eq!(&f[5..7], &20i16.to_le_bytes());
        assert_eq!(f[7], 1);
        match C2s::decode(f[2], &mut NetReader::new(&f[3..])).unwrap() {
            C2s::TileEntityPlacement(d) => assert_eq!(d, p),
            other => panic!("expected 87, got {:?}", other.msg_id()),
        }
    }

    /// W4-g51: the `141 LucyTheAxeMessage` body byte-pins the swapped-pair
    /// trap (`NetMessage.cs:1595-1602`: source, variation, the velocity
    /// floats BEFORE the position ints) and round-trips both directions.
    #[test]
    fn w4_g51_lucy_popup_round_trips() {
        let l = LucyPopup {
            source: 2,
            variation: 5,
            velocity_x: 1.5,
            velocity_y: -2.0,
            x: 100,
            y: 200,
        };
        let mut body = vec![2u8, 5];
        body.extend_from_slice(&1.5f32.to_le_bytes());
        body.extend_from_slice(&(-2.0f32).to_le_bytes());
        body.extend_from_slice(&100i32.to_le_bytes());
        body.extend_from_slice(&200i32.to_le_bytes());
        let c = C2s::LucyPopup(l).encode();
        assert_eq!(c[2], 141);
        assert_eq!(&c[3..], &body);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::LucyPopup(d) => assert_eq!(d, l),
            other => panic!("expected 141, got {:?}", other.msg_id()),
        }
        let f = S2c::LucyPopup(l).encode();
        assert_eq!(f[2], 141);
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::LucyPopup(d) => assert_eq!(d, l),
            other => panic!("expected 141, got {:?}", other.msg_id()),
    }
    }

    /// W4-g51 id-140: kinds 1/2 (the client's town-slime transform requests)
    /// C2s, kind 0 (the host's credits-roll remaining time) S2c — the same
    /// kind byte + int body (`NetMessage.cs:1627-1630`) gated per direction
    /// by the C# readers (`MessageBuffer.cs:4344-4370`).
    #[test]
    fn w4_g51_misc_event_value_c2s_round_trips() {
        // kinds 1/2 are the client's town-slime transform requests
        // (`MessageBuffer.cs:4356-4367`, netMode == 2 host only).
        for (kind, value) in [(1u8, 7i32), (2, 12)] {
            let v = MiscEventValue { kind, value };
            let mut body = vec![kind];
            body.extend_from_slice(&value.to_le_bytes());
            let c = C2s::MiscEventValue(v).encode();
            assert_eq!(c[2], 140);
            assert_eq!(&c[3..], &body);
            match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
                C2s::MiscEventValue(d) => assert_eq!(d, v),
                other => panic!("expected 140, got {:?}", other.msg_id()),
            }
        }
        // kind 0 is the host's credits-roll remaining time (`:4350-4355`,
        // netMode == 1 client only) — S2c, not C2s.
        let v = MiscEventValue { kind: 0, value: 28800 };
        let mut body = vec![0u8];
        body.extend_from_slice(&28800i32.to_le_bytes());
        let f = S2c::MiscEventValue(v).encode();
        assert_eq!(f[2], 140);
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::MiscEventValue(d) => assert_eq!(d, v),
            other => panic!("expected 140, got {:?}", other.msg_id()),
        }
    }

    /// W4-g51: the `143 CrystalInvasionSkip` frame is bodyless — a bare
    /// 3-byte frame (length 3, id 143, no body; `DD2Event.cs:1790`).
    #[test]
    fn w4_g51_crystal_invasion_skip_is_bodyless() {
        let c = C2s::CrystalInvasionSkip.encode();
        assert_eq!(c.len(), 3, "the bare 3-byte frame");
        assert_eq!(c[2], 143);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::CrystalInvasionSkip => {}
            other => panic!("expected 143, got {:?}", other.msg_id()),
        }
    }

    /// W4-g51: the `150 SpectatePlayer` body byte-pins the player+target
    /// pair (`NetMessage.cs:1675-1678`: byte player, short target; -1 stops)
    /// and round-trips both directions.
    #[test]
    fn w4_g51_spectate_player_round_trips() {
        let s = SpectatePlayer {
            player_id: 3,
            target: -1,
        };
        let mut body = vec![3u8];
        body.extend_from_slice(&(-1i16).to_le_bytes());
        let c = C2s::SpectatePlayer(s).encode();
        assert_eq!(c[2], 150);
        assert_eq!(&c[3..], &body);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::SpectatePlayer(d) => assert_eq!(d, s),
            other => panic!("expected 150, got {:?}", other.msg_id()),
        }
        let f = S2c::SpectatePlayer(s).encode();
        assert_eq!(f[2], 150);
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::SpectatePlayer(d) => assert_eq!(d, s),
            other => panic!("expected 150, got {:?}", other.msg_id()),
        }
    }

    /// W4-g51: the `153 NPCDebuffDamage` body byte-pins the slot+damage pair
    /// (`NetMessage.cs:1682-1685`: byte npc, short damage). Deliberate
    /// S2c-only narrowing: the C# reader (`MessageBuffer.cs:4514-4524`) is
    /// not netMode-gated and a C# server applies and relays a client-sent
    /// 153, but the only vanilla sender is `NPC.cs:93121` (server-only), so
    /// no vanilla client emits it; the port's C2s decoder drops 153 (same
    /// documented hardening deviation as `100 NPC_PORTAL_TELEPORT`).
    #[test]
    fn w4_g51_npc_debuff_damage_round_trips() {
        let d = NpcDebuffDamage { npc: 7, damage: 50 };
        let mut body = vec![7u8];
        body.extend_from_slice(&50i16.to_le_bytes());
        let f = S2c::NpcDebuffDamage(d).encode();
        assert_eq!(f[2], 153);
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::NpcDebuffDamage(x) => assert_eq!(x, d),
            other => panic!("expected 153, got {:?}", other.msg_id()),
        }
    }


    /// W4-g51: the `158 ExtraSpawnLoaded` body is one byte
    /// (`NetMessage.cs:1695-1697`); S2c-only.
    #[test]
    fn w4_g51_extra_spawn_loaded_round_trips() {
        let f = S2c::ExtraSpawnLoaded { player_id: 4 }.encode();
        assert_eq!(f[2], 158);
        assert_eq!(&f[3..], &[4]);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::ExtraSpawnLoaded { player_id } => assert_eq!(player_id, 4),
            other => panic!("expected 158, got {:?}", other.msg_id()),
        }
    }

    /// W4-g51: the `159 RequestSection` body byte-pins the two section
    /// indices (`NetMessage.cs:1698-1701` writes shorts, the reader reads
    /// ushorts — same bytes for non-negative indices); C2s-only.
    #[test]
    fn w4_g51_section_request_round_trips() {
        let mut body = Vec::new();
        body.extend_from_slice(&21u16.to_le_bytes());
        body.extend_from_slice(&7u16.to_le_bytes());
        let c = C2s::SectionRequest {
            section_x: 21,
            section_y: 7,
        }
        .encode();
        assert_eq!(c[2], 159);
        assert_eq!(&c[3..], &body);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::SectionRequest {
                section_x,
                section_y,
            } => assert_eq!((section_x, section_y), (21, 7)),
    // ---- W4-g52: the SendData relay arms (NetMessage.cs:1799-1917) ----








    /// The `28` arm (`NetMessage.cs:1856-1867`): a live NPC's strike only
    /// reaches section-active clients; a dead one's reaches everyone. The
    /// window is the 60-tick `SectionInactiveTime` (`ActiveSections.cs:9`).
    #[test]
    fn w4_g52_strike_relays_by_section_activity_or_death() {
        let (server, mut socks) = relay_server_with_peers(3);
        for i in 1..=3 {
            server.set_state(i, slot_state::IN_WORLD);
            server.ensure_sections(i, 900, 600);
        }
        server.mark_section_checked(1, 0, 0, 1000);
        server.mark_section_checked(3, 0, 0, 1000); // the sender
        let strike = S2c::NpcStrike(NpcStrike {
            npc: 0,
            generation: 1,
            damage: 10,
            knock_back: 3.0,
            hit_direction: 1,
            crit: false,
        });
        let live = RelayCtx::Strike {
            dead: false,
            section: (0, 0),
        };
        server.relay_strike(&strike, 3, live, 1000);
        assert_eq!(drained_ids(&mut socks[0]), vec![id::NPC_STRIKE]);
        assert!(
            drained_ids(&mut socks[1]).is_empty(),
            "slot 2 never checked section (0,0) — culled"
        );
        assert!(
            drained_ids(&mut socks[2]).is_empty(),
            "ignoreClient = the striking peer"
        );
        // The window edge: 940 + 60 >= 1000 passes, 1001 fails.
        server.mark_section_checked(2, 0, 0, 940);
        server.relay_strike(&strike, 3, live, 1000);
        assert_eq!(drained_ids(&mut socks[1]), vec![id::NPC_STRIKE]);
        server.relay_strike(&strike, 3, live, 1001);
        assert!(drained_ids(&mut socks[1]).is_empty());
        // Client 1's section was checked at 1000, so it still received the
        // 1000 and 1001 relays above; drain them before the death case.
        assert_eq!(
            drained_ids(&mut socks[0]),
            vec![id::NPC_STRIKE, id::NPC_STRIKE]
        );
        // Death bypasses the section filter for everyone but the sender.
        let dead = RelayCtx::Strike {
            dead: true,
            section: (0, 0),
        };
        server.relay_strike(&strike, 3, dead, 5000);
        assert_eq!(drained_ids(&mut socks[0]), vec![id::NPC_STRIKE]);
        assert_eq!(drained_ids(&mut socks[1]), vec![id::NPC_STRIKE]);
        assert!(drained_ids(&mut socks[2]).is_empty());
    }




    // ---- S1-I-1 W4-f21: the net-id tail census witnesses (WRITTEN NOT RUN,
    // code-only). Each pins the id byte + the exact C# body bytes. ----

    #[test]
    fn w4_f21_unused_melee_strike_is_censused_dead() {
        // `24` — no `SendData(24)` site exists; the writer arm exists
        // (`NetMessage.cs:771-774`: `(short)npc + (byte)player`), but the
        // reader asserts false and reads nothing (`MessageBuffer.cs:1758-1760`).
        // The constant records the id; the writer bytes are documented at
        // the constant, NOT ported as a live codec (an asserting reader has
        // no decode).
        assert_eq!(id::UNUSED_MELEE_STRIKE, 24);
        // The writer shape, pinned as raw bytes for the census record:
        let w = NetWriter::open(id::UNUSED_MELEE_STRIKE).i16(7).u8(3).finish();
        assert_eq!(w[2], 24);
        assert_eq!(&w[3..], &[7, 0, 3]);
        // No S2c/C2s decode arm exists for 24 (the reader asserts).
        assert!(S2c::decode(24, &mut NetReader::new(&[])).is_none());
        assert!(C2s::decode(24, &mut NetReader::new(&[])).is_none());
    }

    #[test]
    fn w4_f21_unused_25_is_a_bare_no_op_frame() {
        // `25` — `[Old("Deprecated. Use NetTextModule instead.")]`
        // (`MessageID.cs:59-60`); the reader's ignore group
        // (`MessageBuffer.cs:4643-4650`) reads nothing.
        let f = S2c::Unused25.encode();
        assert_eq!(f[2], 25);
        assert_eq!(f.len(), 3); // bare frame, no body
        let mut r = NetReader::new(&f[3..]);
        match S2c::decode(f[2], &mut r).expect("decode") {
            S2c::Unused25 => {}
            other => panic!("expected 25, got {:?}", other.msg_id()),
        }
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn w4_f21_release_item_ownership_round_trips_both_directions() {
        // `NetMessage.cs:956-959`: (short)number + (number2 != 0f) bool.
        // `WorldItem.cs:265` sends force=true/false from the client;
        // `:273`'s host notice carries the default false.
        for force in [false, true] {
            let b = ReleaseItemOwnership {
                slot: 399,
                force_assign_to_server: force,
            };
            let mut body = 399i16.to_le_bytes().to_vec();
            body.push(u8::from(force));
            let f = C2s::ReleaseItemOwnership(b).encode();
            assert_eq!(f[2], 39);
            assert_eq!(&f[3..], &body);
            let mut r = NetReader::new(&f[3..]);
            match C2s::decode(f[2], &mut r).expect("decode") {
                C2s::ReleaseItemOwnership(d) => assert_eq!(d, b),
                other => panic!("expected 39, got {:?}", other.msg_id()),
            }
            assert_eq!(r.remaining(), 0);
            let f = S2c::ReleaseItemOwnership(b).encode();
            assert_eq!(f[2], 39);
            assert_eq!(&f[3..], &body);
            match S2c::decode(39, &mut NetReader::new(&f[3..])).expect("decode") {
                S2c::ReleaseItemOwnership(d) => assert_eq!(d, b),
                other => panic!("expected 39, got {:?}", other.msg_id()),
            }
        }
        // Negative slots ride the (short) verbatim; a truncated bool fails.
        let f = C2s::ReleaseItemOwnership(ReleaseItemOwnership {
            slot: -1,
            force_assign_to_server: true,
        })
        .encode();
        assert_eq!(&f[3..], &[0xFF, 0xFF, 1]);
        assert!(C2s::decode(39, &mut NetReader::new(&[1, 0])).is_none());
    }

    #[test]
    fn w4_f21_liquid_update_round_trips_both_directions() {
        // `NetMessage.cs:996-1004`: (short)x + (short)y + tile.liquid byte +
        // tile.liquidType() byte (`Tile.cs:235-238`: (bTileHeader & 0x60)
        // >> 5 — 0 water / 1 lava / 2 honey / 3 shimmer).
        let b = LiquidUpdate {
            x: -12,
            y: 340,
            liquid: 255,
            liquid_type: 3, // shimmer
        };
        let mut body = (-12i16).to_le_bytes().to_vec();
        body.extend_from_slice(&340i16.to_le_bytes());
        body.push(255);
        body.push(3);
        let f = C2s::LiquidUpdate(b).encode();
        assert_eq!(f[2], 48);
        assert_eq!(&f[3..], &body);
        let mut r = NetReader::new(&f[3..]);
        match C2s::decode(f[2], &mut r).expect("decode") {
            C2s::LiquidUpdate(d) => assert_eq!(d, b),
            other => panic!("expected 48, got {:?}", other.msg_id()),
        }
        assert_eq!(r.remaining(), 0);
        let f = S2c::LiquidUpdate(b).encode();
        assert_eq!(f[2], 48);
        assert_eq!(&f[3..], &body);
        match S2c::decode(48, &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::LiquidUpdate(d) => assert_eq!(d, b),
            other => panic!("expected 48, got {:?}", other.msg_id()),
        }
        // The drained-tile shape (`MessageBuffer.cs:2514-2517` re-pushes it).
        let drained = LiquidUpdate {
            x: 5,
            y: 6,
            liquid: 0,
            liquid_type: 0,
        };
        let f = S2c::LiquidUpdate(drained).encode();
        assert_eq!(&f[3..], &[5, 0, 6, 0, 0, 0]);
        // A truncated liquidType byte must not decode.
        assert!(S2c::decode(48, &mut NetReader::new(&body[..5])).is_none());
    }

    #[test]
    fn w4_f21_lock_and_unlock_round_trips() {
        // `NetMessage.cs:1023-1027`: (byte)number2 + (short)number3 +
        // (short)number4 — the player id `number` is NOT on the wire (the
        // host relay re-sends it as 0, `MessageBuffer.cs:2613-2646`).
        for action in [1u8, 2, 3, 0, 255] {
            let b = LockAndUnlock {
                action,
                x: -5,
                y: 1200,
            };
            let mut body = vec![action];
            body.extend_from_slice(&(-5i16).to_le_bytes());
            body.extend_from_slice(&1200i16.to_le_bytes());
            let f = C2s::LockAndUnlock(b).encode();
            assert_eq!(f[2], 52);
            assert_eq!(f.len(), 3 + 5);
            assert_eq!(&f[3..], &body);
            let mut r = NetReader::new(&f[3..]);
            match C2s::decode(f[2], &mut r).expect("decode") {
                C2s::LockAndUnlock(d) => assert_eq!(d, b),
                other => panic!("expected 52, got {:?}", other.msg_id()),
            }
            assert_eq!(r.remaining(), 0);
        }
        // Both directions: the client applies these arms and the host relays
        // them (`MessageBuffer.cs:2613-2646`), so S2c must decode 52 too.
        let s = S2c::LockAndUnlock(LockAndUnlock {
            action: 1,
            x: 0,
            y: 0,
        });
        let sf = s.encode();
        assert_eq!(sf[2], 52);
        match S2c::decode(52, &mut NetReader::new(&sf[3..])).expect("decode") {
            S2c::LockAndUnlock(d) => assert_eq!(
                d,
                LockAndUnlock {
                    action: 1,
                    x: 0,
                    y: 0,
                }
            ),
            other => panic!("expected 52, got {:?}", other.msg_id()),
        }
        // A truncated y must not decode.
        assert!(C2s::decode(52, &mut NetReader::new(&[1, 0, 0, 0])).is_none());
    }

    #[test]
    fn w4_f21_world_evil_bytes_round_trips() {
        // `NetMessage.cs:1064-1068`: tGood, tEvil, tBlood — three raw bytes
        // in the writer's order; the reader assigns the same order
        // (`MessageBuffer.cs:2713-2718`).
        let b = WorldEvilBytes {
            good: 200,
            evil: 100,
            blood: 50,
        };
        let f = S2c::WorldEvilBytes(b).encode();
        assert_eq!(f[2], 57);
        assert_eq!(&f[3..], &[200, 100, 50]);
        let mut r = NetReader::new(&f[3..]);
        match S2c::decode(f[2], &mut r).expect("decode") {
            S2c::WorldEvilBytes(d) => assert_eq!(d, b),
            other => panic!("expected 57, got {:?}", other.msg_id()),
        }
        assert_eq!(r.remaining(), 0);
        // S2c-only: no C2s variant (the reader is netMode==1-gated).
        assert!(C2s::decode(57, &mut NetReader::new(&[1, 2, 3])).is_none());
        // A truncated blood byte must not decode.
        assert!(S2c::decode(57, &mut NetReader::new(&[1, 2])).is_none());
    }


    #[test]
    fn s1_i_1_revenge_marker_round_trips() {
        // `CoinLossRevengeSystem.cs:299-310` (WriteSelfTo) vs `:335-348`
        // (AddMarkerFromReader): int, Vector2, int, float, int, int, int,
        // float, bool.
        let m = RevengeMarker {
            unique_id: 9,
            x: 1234.5,
            y: 678.25,
            npc_net_id: 44,
            npc_hp_percent: 0.75,
            npc_type: 26,
            npc_ai_style: 3,
            coins_value: 50000,
            base_value: 12.5,
            spawned_from_statue: true,
        };
        let f = S2c::RevengeMarker(m).encode();
        assert_eq!(f[2], 126);
        let mut body = Vec::new();
        body.extend_from_slice(&9i32.to_le_bytes());
        body.extend_from_slice(&1234.5f32.to_le_bytes());
        body.extend_from_slice(&678.25f32.to_le_bytes());
        body.extend_from_slice(&44i32.to_le_bytes());
        body.extend_from_slice(&0.75f32.to_le_bytes());
        body.extend_from_slice(&26i32.to_le_bytes());
        body.extend_from_slice(&3i32.to_le_bytes());
        body.extend_from_slice(&50000i32.to_le_bytes());
        body.extend_from_slice(&12.5f32.to_le_bytes());
        body.push(1);
        assert_eq!(&f[3..], &body);
        let mut r = NetReader::new(&f[3..]);
        match S2c::decode(f[2], &mut r).expect("decode") {
            S2c::RevengeMarker(d) => assert_eq!(d, m),
            other => panic!("expected 126, got {:?}", other.msg_id()),
        }
        assert_eq!(r.remaining(), 0);
        // S2c-only: no C2s variant (the reader is netMode==1-gated).
        assert!(C2s::decode(126, &mut NetReader::new(&body)).is_none());
        // A truncated statue bool must not decode.
        assert!(S2c::decode(126, &mut NetReader::new(&body[..body.len() - 1])).is_none());
    }

    #[test]
    fn w4_f21_instrument_sound_round_trips_both_directions() {
        // `NetMessage.cs:1069-1072`: (byte)number + raw float number2 (no
        // cast — the pitch rides as a full float, `Player.cs:47026`'s num6).
        let b = InstrumentSound {
            player_id: 4,
            pitch: 0.45,
        };
        let mut body = vec![4u8];
        body.extend_from_slice(&0.45f32.to_le_bytes());
        let f = C2s::InstrumentSound(b).encode();
        assert_eq!(f[2], 58);
        assert_eq!(&f[3..], &body);
        let mut r = NetReader::new(&f[3..]);
        match C2s::decode(f[2], &mut r).expect("decode") {
            C2s::InstrumentSound(d) => assert_eq!(d, b),
            other => panic!("expected 58, got {:?}", other.msg_id()),
        }
        assert_eq!(r.remaining(), 0);
        let f = S2c::InstrumentSound(b).encode();
        assert_eq!(f[2], 58);
        match S2c::decode(58, &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::InstrumentSound(d) => assert_eq!(d, b),
            other => panic!("expected 58, got {:?}", other.msg_id()),
        }
        // A negative pitch rides verbatim (the drums' num9 can be negative
        // before the round; the wire is the raw float).
        let neg = InstrumentSound {
            player_id: 0,
            pitch: -0.25,
        };
        let f = C2s::InstrumentSound(neg).encode();
        let mut body = vec![0u8];
        body.extend_from_slice(&(-0.25f32).to_le_bytes());
        assert_eq!(&f[3..], &body);
        // A truncated pitch must not decode.
        assert!(C2s::decode(58, &mut NetReader::new(&[4, 0, 0])).is_none());
    }

    #[test]
    fn w4_f21_quests_count_sync_round_trips_both_directions() {
        // `NetMessage.cs:1162-1166`: (byte)number + raw int
        // anglerQuestsFinished + raw int golferScoreAccumulated.
        let b = QuestsCountSync {
            player_id: 2,
            angler_quests_finished: 42,
            golfer_score: 1_000_000_000, // the AccumulateGolfingScore cap
        };
        let mut body = vec![2u8];
        body.extend_from_slice(&42i32.to_le_bytes());
        body.extend_from_slice(&1_000_000_000i32.to_le_bytes());
        let f = C2s::QuestsCountSync(b).encode();
        assert_eq!(f[2], 76);
        assert_eq!(f.len(), 3 + 9);
        assert_eq!(&f[3..], &body);
        let mut r = NetReader::new(&f[3..]);
        match C2s::decode(f[2], &mut r).expect("decode") {
            C2s::QuestsCountSync(d) => assert_eq!(d, b),
            other => panic!("expected 76, got {:?}", other.msg_id()),
        }
        assert_eq!(r.remaining(), 0);
        let f = S2c::QuestsCountSync(b).encode();
        assert_eq!(f[2], 76);
        match S2c::decode(76, &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::QuestsCountSync(d) => assert_eq!(d, b),
            other => panic!("expected 76, got {:?}", other.msg_id()),
        }
        // A truncated golf score must not decode.
        assert!(S2c::decode(76, &mut NetReader::new(&body[..8])).is_none());
    }

    #[test]
    fn w4_f21_place_object_round_trips_both_directions() {
        // `NetMessage.cs:1179-1187`: (short)x + (short)y + (short)type +
        // (short)style + (byte)alt + (sbyte)random + (number7 == 1) bool.
        let b = PlaceObject {
            x: -3,
            y: 500,
            kind: 21, // a chest
            style: 4,
            alternative: 2,
            random: -7,
            direction: true,
        };
        let mut body = (-3i16).to_le_bytes().to_vec();
        body.extend_from_slice(&500i16.to_le_bytes());
        body.extend_from_slice(&21i16.to_le_bytes());
        body.extend_from_slice(&4i16.to_le_bytes());
        body.push(2);
        body.push((-7i8) as u8);
        body.push(1);
        let f = C2s::PlaceObject(b).encode();
        assert_eq!(f[2], 79);
        // eight bytes of shorts + alt + random + direction = 11 body bytes.
        assert_eq!(f.len(), 3 + 11);
        assert_eq!(&f[3..], &body);
        let mut r = NetReader::new(&f[3..]);
        match C2s::decode(f[2], &mut r).expect("decode") {
            C2s::PlaceObject(d) => assert_eq!(d, b),
            other => panic!("expected 79, got {:?}", other.msg_id()),
        }
        assert_eq!(r.remaining(), 0);
        let f = S2c::PlaceObject(b).encode();
        assert_eq!(f[2], 79);
        match S2c::decode(79, &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::PlaceObject(d) => assert_eq!(d, b),
            other => panic!("expected 79, got {:?}", other.msg_id()),
        }
        // direction=false rides as 0 (the reader maps it to -1).
        let left = PlaceObject {
            direction: false,
            ..b
        };
        let f = C2s::PlaceObject(left).encode();
        assert_eq!(*f.last().unwrap(), 0);
        // A truncated direction byte must not decode (the body is 11 bytes;
        // drop the trailing direction).
        assert!(C2s::decode(79, &mut NetReader::new(&body[..10])).is_none());
    }


    #[test]
    fn s1_i_1_projectile_trackers_round_trips() {
        // `NetMessage.cs:1639-1646`: (byte)number + two
        // TrackedProjectileReference.Write bodies — (int)Key + (short)type
        // (`TrackedProjectileReference.cs:22-26`).
        let t = ProjectileTrackers {
            player_id: 6,
            piggy_bank: TrackedProjectileRef {
                key: 123456,
                kind: 700,
            },
            void_lens: TrackedProjectileRef {
                key: -2,
                kind: 701,
            },
        };
        let f = S2c::ProjectileTrackers(t).encode();
        assert_eq!(f[2], 142);
        let mut body = vec![6];
        body.extend_from_slice(&123456i32.to_le_bytes());
        body.extend_from_slice(&700i16.to_le_bytes());
        body.extend_from_slice(&(-2i32).to_le_bytes());
        body.extend_from_slice(&701i16.to_le_bytes());
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::ProjectileTrackers(d) => assert_eq!(d, t),
            other => panic!("expected 142, got {:?}", other.msg_id()),
        }
        let c = C2s::ProjectileTrackers(t).encode();
        assert_eq!(c[2], 142);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::ProjectileTrackers(d) => assert_eq!(d, t),
            other => panic!("expected 142, got {:?}", other.msg_id()),
        }
    }

    #[test]
    fn w4_f21_tile_entity_placement_round_trips() {
        // `NetMessage.cs:1240-1244`: (short)x + (short)y + (byte)type —
        // the type is the manager's registration id
        // (`TileEntitiesManager.cs:26-39`: ItemFrame = 1).
        let b = TileEntityPlacement {
            x: -8,
            y: 900,
            kind: 1,
        };
        let mut body = (-8i16).to_le_bytes().to_vec();
        body.extend_from_slice(&900i16.to_le_bytes());
        body.push(1);
        let f = C2s::TileEntityPlacement(b).encode();
        assert_eq!(f[2], 87);
        assert_eq!(&f[3..], &body);
        let mut r = NetReader::new(&f[3..]);
        match C2s::decode(f[2], &mut r).expect("decode") {
            C2s::TileEntityPlacement(d) => assert_eq!(d, b),
            other => panic!("expected 87, got {:?}", other.msg_id()),
        }
        assert_eq!(r.remaining(), 0);
        // C2s-only: the reader is host-gated, no S2c variant.
        assert!(S2c::decode(87, &mut NetReader::new(&body)).is_none());
        // A truncated type byte must not decode.
        assert!(C2s::decode(87, &mut NetReader::new(&body[..4])).is_none());
    }

    #[test]
    fn w4_f21_tile_entity_sharing_item_frame_round_trips() {
        use tr_core::tile_entities::{TeData, TeItem, TeKind, TileEntity};
        // `NetMessage.cs:1229-1239` + `TileEntity.cs:173-197` (net path):
        // int id + bool + type byte + (short)x + (short)y + extra data.
        // ItemFrame's extra is one (short)type + (byte)prefix + (short)stack
        // (`TEItemFrame.cs:40-45`).
        let e = TileEntity {
            id: 0,
            x: 100,
            y: 200,
            kind: TeKind::ItemFrame,
            data: TeData::Item(Some(TeItem {
                kind: 3093,
                prefix: 81,
                stack: 1,
            })),
        };
        let mut w = tr_core::binio::Writer::new();
        e.write_net(&mut w);
        let record = w.into_inner();
        // `TileEntity.Write(writer, ent, networkSend: true)`
        // (`TileEntity.cs:173-197`): type byte 1 (ItemFrame), x=100, y=200,
        // then `TEItemFrame.WriteExtraData` (`TEItemFrame.cs:42-44`):
        // (short)type 3093 = 0x0C15, (byte)prefix 81, (short)stack 1 — 10
        // bytes, no entity id (it rides the body's leading int).
        let expected_record = vec![0x01u8, 100, 0, 200, 0, 0x15, 0x0C, 81, 1, 0];
        assert_eq!(record.len(), 10);
        assert_eq!(record, expected_record, "the C# TEItemFrame network record");
        let t = TileEntitySharing {
            id: 42,
            record: record.clone(),
        };
        let mut body = 42i32.to_le_bytes().to_vec();
        body.push(1); // exists
        body.extend_from_slice(&expected_record);
        let f = S2c::TileEntitySharing(t.clone()).encode();
        assert_eq!(f[2], 86);
        assert_eq!(f.len(), 3 + 4 + 1 + 10);
        assert_eq!(&f[3..], &body);
        let mut r = NetReader::new(&f[3..]);
        match S2c::decode(f[2], &mut r).expect("decode") {
            S2c::TileEntitySharing(d) => assert_eq!(d, t),
            other => panic!("expected 86, got {:?}", other.msg_id()),
        }
        assert_eq!(r.remaining(), 0);
    }

    // ---- S1-I-1 wave B (W4-d92): the NPC family's second half ----

    #[test]
    fn w4_f21_tile_entity_sharing_doll_hat_rack_flags() {
        use tr_core::tile_entities::{TeData, TeItem, TeKind, TileEntity};
        // The doll's three flag bytes + pose (`TEDisplayDoll.cs:159-184`):
        // equip[0] + equip[8] (bits3[1]) + dyes[8] (bits3[2]) + misc[0]
        // (bits3[0]) non-air; the triples ride equips->dyes->misc in order.
        let mut equip = [None; 9];
        let mut dyes = [None; 9];
        let mut misc: Option<TeItem> = None;
        equip[0] = Some(TeItem { kind: 100, prefix: 0, stack: 1 });
        equip[8] = Some(TeItem { kind: 200, prefix: 5, stack: 1 });
        dyes[8] = Some(TeItem { kind: 300, prefix: 0, stack: 1 });
        misc = Some(TeItem { kind: 400, prefix: 2, stack: 1 });
        let e = TileEntity {
            id: 0,
            x: 10,
            y: 20,
            kind: TeKind::DisplayDoll,
            data: TeData::DisplayDoll { equip, dye: dyes, misc, pose: 3 },
        };
        let mut w = tr_core::binio::Writer::new();
        e.write_net(&mut w);
        let record = w.into_inner();
        let t = TileEntitySharing {
            id: 7,
            record: record.clone(),
        };
        let f = S2c::TileEntitySharing(t.clone()).encode();
        assert_eq!(f[2], 86);
        // body: id(4) + exists(1) + type(1) + x(2) + y(2) + b1(1) + b2(1)
        // + pose(1) + b3(1) + 4 triples x 5 bytes.
        let b = &f[3..];
        assert_eq!(b[4], 1); // exists
        assert_eq!(b[5], 3); // DisplayDoll
        assert_eq!(b[10], 0b0000_0001); // b1: equip[0]
        assert_eq!(b[11], 0); // b2: no low dyes
        assert_eq!(b[12], 3); // pose
        assert_eq!(b[13], 0b0000_0111); // b3: misc + equip8 + dye8
        assert_eq!(f.len(), 3 + 14 + 20);
        let mut r = NetReader::new(b);
        match S2c::decode(86, &mut r).expect("decode") {
            S2c::TileEntitySharing(d) => assert_eq!(d, t),
            other => panic!("expected 86, got {:?}", other.msg_id()),
        }
        assert_eq!(r.remaining(), 0);
        // The hat rack's single flag byte (`TEHatRack.cs:58-63`): items[1]
        // + dyes[0] non-air -> bits 1 and 2.
        let items = [None, Some(TeItem { kind: 500, prefix: 0, stack: 1 })];
        let dyes = [Some(TeItem { kind: 600, prefix: 1, stack: 1 }), None];
        let e = TileEntity {
            id: 0,
            x: 1,
            y: 2,
            kind: TeKind::HatRack,
            data: TeData::HatRack(items, dyes),
        };
        let mut w = tr_core::binio::Writer::new();
        e.write_net(&mut w);
        let t = TileEntitySharing {
            id: 8,
            record: w.into_inner(),
        };
        let f = S2c::TileEntitySharing(t.clone()).encode();
        let b = &f[3..];
        assert_eq!(b[5], 5); // HatRack
        assert_eq!(b[10], 0b0000_0110); // items[1] | dyes[0]
        assert_eq!(f.len(), 3 + 11 + 10);
        match S2c::decode(86, &mut NetReader::new(b)).expect("decode") {
            S2c::TileEntitySharing(d) => assert_eq!(d, t),
            other => panic!("expected 86, got {:?}", other.msg_id()),
        }
        // LogicSensor writes NOTHING on the net path
        // (`TELogicSensor.cs:380-387`'s !networkSend gate); the pylon has
        // no override at all.
        for kind in [TeKind::LogicSensor, TeKind::TeleportationPylon] {
            let e = TileEntity {
                id: 0,
                x: 3,
                y: 4,
                kind,
                data: TeData::None,
            };
            let mut w = tr_core::binio::Writer::new();
            e.write_net(&mut w);
            let t = TileEntitySharing {
                id: 9,
                record: w.into_inner(),
            };
            let f = S2c::TileEntitySharing(t.clone()).encode();
            assert_eq!(f.len(), 3 + 10); // id + bool + type + position only
            match S2c::decode(86, &mut NetReader::new(&f[3..])).expect("decode") {
                S2c::TileEntitySharing(d) => assert_eq!(d, t),
                other => panic!("expected 86, got {:?}", other.msg_id()),
            }
        }
        // The leashed anchors' (short)itemType tail
        // (`TELeashedEntityAnchorWithItem.cs:10-13`).
        let e = TileEntity {
            id: 0,
            x: 5,
            y: 6,
            kind: TeKind::KiteAnchor,
            data: TeData::Anchor(4765),
        };
        let mut w = tr_core::binio::Writer::new();
        e.write_net(&mut w);
        let t = TileEntitySharing {
            id: 10,
            record: w.into_inner(),
        };
        let f = S2c::TileEntitySharing(t.clone()).encode();
        assert_eq!(&f[3 + 10..], &4765i16.to_le_bytes());
        match S2c::decode(86, &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::TileEntitySharing(d) => assert_eq!(d, t),
            other => panic!("expected 86, got {:?}", other.msg_id()),
        }
    }

    #[test]
    fn w4_f21_item_tweaker_round_trips() {
        // `NetMessage.cs:1245-1301`: (short)slot + BitsByte 1 + gated
        // fields; BitsByte 2 rides only under bit 7. The CommonCode.cs
        // sends pass number2 = 1f (`CommonCode.cs:68-74`), so bitsByte6 =
        // (byte)1 → bit 0 = `inner.color.PackedValue` (`uint`,
        // `NetMessage.cs:1252-1255`), NOT damage (bit 1, `:1256-1259`).
        let color_only = ItemTweaker {
            slot: 12,
            flags: BitsByte(0b0000_0001),
            color: 0xFF_80_40_20,
            ..Default::default()
        };
        let f = S2c::ItemTweaker(color_only).encode();
        assert_eq!(f[2], 88);
        let mut body = 12i16.to_le_bytes().to_vec();
        body.push(0b0000_0001); // bit 0: color
        body.extend_from_slice(&0xFF_80_40_20u32.to_le_bytes());
        assert_eq!(&f[3..], &body);
        let mut r = NetReader::new(&f[3..]);
        match S2c::decode(f[2], &mut r).expect("decode") {
            S2c::ItemTweaker(d) => assert_eq!(d, color_only),
            other => panic!("expected 88, got {:?}", other.msg_id()),
        }
        assert_eq!(r.remaining(), 0);
        // The full two-byte form: every field set.
        let full = ItemTweaker {
            slot: 400,
            flags: BitsByte(0xFF),
            color: 0xFF_80_40_20,
            damage: 999,
            knockback: 7.5,
            use_animation: 20,
            use_time: 15,
            shoot: -3,
            shoot_speed: 12.25,
            flags2: BitsByte(0b0011_1100),
            scale: 1.5,
            ammo: 40,
            use_ammo: 97,
            not_ammo: true,
        };
        let f = S2c::ItemTweaker(full).encode();
        let b = &f[3..];
        assert_eq!(b[2], 0xFF); // all 8 bits of BitsByte 1
        // b1 fields: color 4 + damage 2 + kb 4 + anim 2 + time 2 + shoot 2
        // + speed 4 = 20 bytes, then BitsByte 2 at offset 2+1+20 = 23.
        assert_eq!(b[23], 0b0011_1100); // bits 2-5 of BitsByte 2
        let mut r = NetReader::new(b);
        match S2c::decode(88, &mut r).expect("decode") {
            S2c::ItemTweaker(d) => assert_eq!(d, full),
            other => panic!("expected 88, got {:?}", other.msg_id()),
        }
        assert_eq!(r.remaining(), 0);
        // The empty form: slot + a zero flag byte, no second byte. The slot
        // must be in 0..=400 (`MessageBuffer.cs:3407`, enforced by
        // `ItemTweaker::read_from`); 400 is the C# maximum reachable slot.
        let empty = ItemTweaker { slot: 400, ..Default::default() };
        let f = S2c::ItemTweaker(empty).encode();
        assert_eq!(&f[3..], &[0x90, 0x01, 0]);
        match S2c::decode(88, &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::ItemTweaker(d) => assert_eq!(d, empty),
            other => panic!("expected 88, got {:?}", other.msg_id()),
        }
        // Out-of-range slots are dropped before the flag byte is read
        // (`MessageBuffer.cs:3406-3410`: num8 < 0 || num8 > 400).
        assert!(S2c::decode(88, &mut NetReader::new(&[0xFF, 0xFF, 0])).is_none());
        assert!(S2c::decode(88, &mut NetReader::new(&[0x91, 0x01, 0])).is_none());
        // A second-byte-only tweak still rides bit 7 + the byte.
        let scale_only = ItemTweaker {
            slot: 0,
            flags: BitsByte(0b1000_0000),
            scale: 2.0,
            flags2: BitsByte(0b0000_0100),
            ..Default::default()
        };
        let f = S2c::ItemTweaker(scale_only).encode();
        assert_eq!(&f[3..5], &[0, 0]);
        assert_eq!(f[5], 0b1000_0000); // bit 7 only
        assert_eq!(f[6], 0b0000_0100); // scale bit 2
        // A truncated gated field must not decode.
        assert!(S2c::decode(88, &mut NetReader::new(&[12, 0, 2, 50])).is_none());
    }

    #[test]
    fn w4_f21_item_frame_try_placing_round_trips() {
        // `NetMessage.cs:1302-1311`: (short)x + (short)y + (short)type +
        // prefix byte + (short)stack — the player/slot indices select the
        // item on the writer side only, never on the wire.
        let b = TryPlacingItem {
            x: -2,
            y: 700,
            kind: 3093,
            prefix: 81,
            stack: 1,
        };
        let mut body = (-2i16).to_le_bytes().to_vec();
        body.extend_from_slice(&700i16.to_le_bytes());
        body.extend_from_slice(&3093i16.to_le_bytes());
        body.push(81);
        body.extend_from_slice(&1i16.to_le_bytes());
        let f = C2s::ItemFrameTryPlacing(b).encode();
        assert_eq!(f[2], 89);
        assert_eq!(f.len(), 3 + 9);
        assert_eq!(&f[3..], &body);
        let mut r = NetReader::new(&f[3..]);
        match C2s::decode(f[2], &mut r).expect("decode") {
            C2s::ItemFrameTryPlacing(d) => assert_eq!(d, b),
            other => panic!("expected 89, got {:?}", other.msg_id()),
        }
        assert_eq!(r.remaining(), 0);
        // C2s-only: the reader is host-gated.
        assert!(S2c::decode(89, &mut NetReader::new(&body)).is_none());
        // A truncated stack must not decode.
        assert!(C2s::decode(89, &mut NetReader::new(&body[..8])).is_none());
    }

    #[test]
    fn w4_f21_spawn_instanced_item_shares_the_case_21_body() {
        // `NetMessage.cs:652-676`: case 21 (`:652`) and case 90 (`:653`)
        // share the writer — the same ItemState bytes under a different id
        // byte. Slot 400 is the C# maximum reachable index (`Main.item` has
        // 401 entries, `Main.cs:1720`; 400 is special-cased at
        // `MessageBuffer.cs:1554`).
        let d = ItemState {
            slot: 400,
            x: 100.5,
            y: -20.25,
            vx: 1.0,
            vy: -2.0,
            stack: 3,
            prefix: 81,
            kind: 757,
            shimmered: false,
            shimmer_time: 0.0,
            enemy_grab_delay: 0,
            ownership: 0,
        };
        let f90 = S2c::SpawnInstancedItem(Box::new(d)).encode();
        let f21 = S2c::ItemState(Box::new(d)).encode();
        assert_eq!(f90[2], 90);
        assert_eq!(f21[2], 21);
        assert_eq!(&f90[3..], &f21[3..]); // identical bodies
        let mut r = NetReader::new(&f90[3..]);
        match S2c::decode(f90[2], &mut r).expect("decode") {
            S2c::SpawnInstancedItem(got) => assert_eq!(*got, d),
            other => panic!("expected 90, got {:?}", other.msg_id()),
        }
        assert_eq!(r.remaining(), 0);
        // The shimmer tail rides the shared body too.
        let sh = ItemState { shimmered: true, shimmer_time: 12.5, ..d };
        let f = S2c::SpawnInstancedItem(Box::new(sh)).encode();
        match S2c::decode(90, &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::SpawnInstancedItem(got) => assert_eq!(*got, sh),
            other => panic!("expected 90, got {:?}", other.msg_id()),
        }
        // Deliberate S2c-only narrowing: the C# reader (`MessageBuffer.cs:1497-1588`,
        // `case 21: case 90:`) is not netMode-gated and a C# server applies
        // and relays a client-sent 90, but the only vanilla sender is
        // `WorldItem.MakeInstanced` (`WorldItem.cs:330-345`, netMode == 2
        // only), so no vanilla client emits 90; the port's C2s decoder drops it.
        assert!(C2s::decode(90, &mut NetReader::new(&f90[3..])).is_none());
    }

    #[test]
    fn w4_f21_social_handshake_is_a_bare_whitelisted_frame() {
        // `93` — the reader ignore group's last member
        // (`MessageBuffer.cs:4643-4650`); unlike 15/25/26/44/67/83 it IS
        // accept-gate-whitelisted pre-spawn (`:166`'s `b != 93` escape).
        let f = S2c::SocialHandshake.encode();
        assert_eq!(f[2], 93);
        assert_eq!(f.len(), 3);
        let mut r = NetReader::new(&f[3..]);
        match S2c::decode(f[2], &mut r).expect("decode") {
            S2c::SocialHandshake => {}
            other => panic!("expected 93, got {:?}", other.msg_id()),
        }
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn w4_f21_dev_commands_round_trips_both_directions() {
        // `NetMessage.cs:1357-1362`: plain string (NOT NetworkText) + int
        // + float + float. `DebugOptions.cs:68`'s /showdebug shape.
        let d = DevCommands {
            command: "/showdebug".to_string(),
            number: 0,
            number2: 1.0,
            number3: 0.0,
        };
        let mut body = vec![10u8]; // the 7-bit length of "/showdebug"
        body.extend_from_slice(b"/showdebug");
        body.extend_from_slice(&0i32.to_le_bytes());
        body.extend_from_slice(&1.0f32.to_le_bytes());
        body.extend_from_slice(&0.0f32.to_le_bytes());
        let f = C2s::DevCommands(d.clone()).encode();
        assert_eq!(f[2], 94);
        assert_eq!(&f[3..], &body);
        let mut r = NetReader::new(&f[3..]);
        match C2s::decode(f[2], &mut r).expect("decode") {
            C2s::DevCommands(got) => assert_eq!(got, d),
            other => panic!("expected 94, got {:?}", other.msg_id()),
        }
        assert_eq!(r.remaining(), 0);
        let f = S2c::DevCommands(d.clone()).encode();
        assert_eq!(f[2], 94);
        match S2c::decode(94, &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::DevCommands(got) => assert_eq!(got, d),
            other => panic!("expected 94, got {:?}", other.msg_id()),
        }
        // The /setserverping shape carries a real int + float
        // (`DebugOptions.cs:70`: number2 = Shared_ServerPing).
        let ping = DevCommands {
            command: "/setserverping".to_string(),
            number: 0,
            number2: 250.0,
            number3: 0.0,
        };
        let f = C2s::DevCommands(ping.clone()).encode();
        match C2s::decode(94, &mut NetReader::new(&f[3..])).expect("decode") {
            C2s::DevCommands(got) => assert_eq!(got, ping),
            other => panic!("expected 94, got {:?}", other.msg_id()),
        }
        // A truncated float tail must not decode.
        assert!(C2s::decode(94, &mut NetReader::new(&body[..body.len() - 1])).is_none());
    }

    #[test]
    fn w4_f21_shop_override_writer_shape_and_reader_shape_round_trip() {
        // The port's encoder follows the C# 1.4.6.2 writer
        // (`NetMessage.cs:1417-1424`): byte slot + short type + FLOAT stack
        // (`:1420`, negative (short) floored to 0f) + byte prefix + int value
        // + byte buyOnce = 13 body bytes. The C# reader (`MessageBuffer.cs:3815-3820`)
        // reads a short stack (11 body bytes); the decoder accepts both shapes.
        let s = ShopOverride {
            slot: 3,
            kind: 757,
            stack: 5,
            prefix: 81,
            value: 10000,
            buy_once: true,
        };
        let f = S2c::ShopOverride(s).encode();
        assert_eq!(f[2], 104);
        let mut body = vec![3u8];
        body.extend_from_slice(&757i16.to_le_bytes());
        body.extend_from_slice(&5.0f32.to_le_bytes());
        body.push(81);
        body.extend_from_slice(&10000i32.to_le_bytes());
        body.push(1);
        assert_eq!(&f[3..], &body);
        assert_eq!(f.len(), 3 + 13);
        // The decoder reads the writer shape back.
        let mut r = NetReader::new(&f[3..]);
        match S2c::decode(104, &mut r).expect("decode") {
            S2c::ShopOverride(d) => {
                assert_eq!(d.slot, 3);
                assert_eq!(d.kind, 757);
                assert_eq!(d.stack, 5);
                assert_eq!(d.prefix, 81);
                assert_eq!(d.value, 10000);
                assert!(d.buy_once);
            }
            other => panic!("expected 104, got {:?}", other.msg_id()),
        }
        assert_eq!(r.remaining(), 0);
        // The negative-stack clamp: (short)-3 < 0 -> the writer sends 0f.
        let neg = ShopOverride { stack: -3, ..s };
        let f = S2c::ShopOverride(neg).encode();
        assert_eq!(&f[6..10], &0.0f32.to_le_bytes());
        // The reader's 11-byte shape (short stack) still decodes to the same body.
        let mut reader_body = vec![3u8];
        reader_body.extend_from_slice(&757i16.to_le_bytes());
        reader_body.extend_from_slice(&5i16.to_le_bytes());
        reader_body.push(81);
        reader_body.extend_from_slice(&10000i32.to_le_bytes());
        reader_body.push(1);
        assert_eq!(reader_body.len(), 11);
        match S2c::decode(104, &mut NetReader::new(&reader_body)).expect("reader decode") {
            S2c::ShopOverride(d) if d == s => {}
            other => panic!("expected 104, got {:?}", other.msg_id()),
        }
        // S2c-only: no C2s arm.
        assert!(C2s::decode(104, &mut NetReader::new(&body)).is_none());
    }

    #[test]
    fn w4_f21_gem_lock_toggle_round_trips() {
        // `NetMessage.cs:1425-1429`: (short)x + (short)y + (number3 == 1f)
        // bool — `Player.cs:32547` sends 1f (on), `:32559` the default 0f.
        for on in [true, false] {
            let b = GemLockToggle { x: -9, y: 800, on };
            let mut body = (-9i16).to_le_bytes().to_vec();
            body.extend_from_slice(&800i16.to_le_bytes());
            body.push(u8::from(on));
            let f = C2s::GemLockToggle(b).encode();
            assert_eq!(f[2], 105);
            assert_eq!(&f[3..], &body);
            let mut r = NetReader::new(&f[3..]);
            match C2s::decode(f[2], &mut r).expect("decode") {
                C2s::GemLockToggle(d) => assert_eq!(d, b),
                other => panic!("expected 105, got {:?}", other.msg_id()),
            }
            assert_eq!(r.remaining(), 0);
        }
        // C2s-only in practice: no S2c variant.
        assert!(S2c::decode(105, &mut NetReader::new(&[0, 0, 0, 0, 1])).is_none());
        // A truncated bool must not decode.
        assert!(C2s::decode(105, &mut NetReader::new(&[0, 0, 0, 0])).is_none());
    }

    #[test]
    fn w4_f21_toggle_party_is_a_bodyless_client_ask() {
        // `111` has NO writer case — `SendData(111)` (BirthdayParty.cs:154)
        // writes only the frame header; the host reader reads nothing
        // (`MessageBuffer.cs:3911-3916`).
        let f = C2s::ToggleParty.encode();
        assert_eq!(f[2], 111);
        assert_eq!(f.len(), 3);
        let mut r = NetReader::new(&f[3..]);
        match C2s::decode(f[2], &mut r).expect("decode") {
            C2s::ToggleParty => {}
            other => panic!("expected 111, got {:?}", other.msg_id()),
        }
        assert_eq!(r.remaining(), 0);
        // C2s-only: no S2c arm (the reader is host-gated).
        assert!(S2c::decode(111, &mut NetReader::new(&[])).is_none());
    }

    #[test]
    fn w4_f21_combat_text_string_round_trips() {
        // `NetMessage.cs:1201-1209`: float x + float y + WriteRGB +
        // NetworkText — the 81 int twin's text half (d98 owns 81).
        let c = CombatTextString {
            x: 123.75,
            y: -45.5,
            color: Rgb(255, 240, 20),
            text: NetText::literal("Immune!"),
        };
        let f = S2c::CombatTextString(c.clone()).encode();
        assert_eq!(f[2], 119);
        let mut body = 123.75f32.to_le_bytes().to_vec();
        body.extend_from_slice(&(-45.5f32).to_le_bytes());
        body.extend_from_slice(&[255, 240, 20]);
        body.push(0); // literal mode
        body.push(7); // "Immune!" length
        body.extend_from_slice(b"Immune!");
        assert_eq!(&f[3..], &body);
        let mut r = NetReader::new(&f[3..]);
        match S2c::decode(f[2], &mut r).expect("decode") {
            S2c::CombatTextString(d) => assert_eq!(d, c),
            other => panic!("expected 119, got {:?}", other.msg_id()),
        }
        assert_eq!(r.remaining(), 0);
        // The raw floats ride (the reader's (int) truncation is apply-side).
        // S2c-only: no C2s arm.
        assert!(C2s::decode(119, &mut NetReader::new(&body)).is_none());
        // A truncated text must not decode.
        assert!(S2c::decode(119, &mut NetReader::new(&body[..body.len() - 1])).is_none());
    }

    #[test]
    fn w4_f21_display_doll_sync_round_trips_both_directions() {
        // `NetMessage.cs:1488-1504`: (byte)player + int id + (byte)slot +
        // (byte)command + WriteData. Command 0/1/3 = the WriteItem slot
        // order (ushort type + ushort STACK + byte PREFIX —
        // TEDisplayDoll.cs:770-776), command 2 = the pose byte.
        let d = DisplayDollSync {
            player_id: 1,
            entity_id: 77,
            item_index: 4,
            command: 0,
            data: DollSyncData::Item(TeItem { kind: 100, prefix: 81, stack: 1 }),
        };
        let mut body = vec![1u8];
        body.extend_from_slice(&77i32.to_le_bytes());
        body.push(4);
        body.push(0);
        body.extend_from_slice(&100u16.to_le_bytes());
        body.extend_from_slice(&1u16.to_le_bytes()); // stack BEFORE prefix
        body.push(81);
        let f = C2s::DisplayDollSync(d).encode();
        assert_eq!(f[2], 121);
        assert_eq!(&f[3..], &body);
        let mut r = NetReader::new(&f[3..]);
        match C2s::decode(f[2], &mut r).expect("decode") {
            C2s::DisplayDollSync(got) => assert_eq!(got, d),
            other => panic!("expected 121, got {:?}", other.msg_id()),
        }
        assert_eq!(r.remaining(), 0);
        let f = S2c::DisplayDollSync(d).encode();
        assert_eq!(f[2], 121);
        match S2c::decode(121, &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::DisplayDollSync(got) => assert_eq!(got, d),
            other => panic!("expected 121, got {:?}", other.msg_id()),
        }
        // The pose command (2) carries ONE byte
        // (`TEDisplayDoll.cs:797-801`, the :921 pose-sync send).
        let pose = DisplayDollSync {
            command: 2,
            item_index: 3, // the pose rides item_index at :921
            data: DollSyncData::Pose(3),
            ..d
        };
        let f = C2s::DisplayDollSync(pose).encode();
        assert_eq!(f.len(), 3 + 7 + 1);
        match C2s::decode(121, &mut NetReader::new(&f[3..])).expect("decode") {
            C2s::DisplayDollSync(got) => assert_eq!(got, pose),
            other => panic!("expected 121, got {:?}", other.msg_id()),
        }
        // The dummy fallback is byte-width-identical: command 2 → one
        // zero byte (decodes Pose(0)); else int 0 + byte 0 (decodes an
        // air TeItem) — `WriteDummySync` :836-845.
        let dummy_pose = DisplayDollSync { command: 2, data: DollSyncData::Dummy, ..d };
        let f = C2s::DisplayDollSync(dummy_pose).encode();
        assert_eq!(*f.last().unwrap(), 0);
        match C2s::decode(121, &mut NetReader::new(&f[3..])).expect("decode") {
            C2s::DisplayDollSync(got) => assert_eq!(got.data, DollSyncData::Pose(0)),
            other => panic!("expected 121, got {:?}", other.msg_id()),
        }
        let dummy_item = DisplayDollSync { command: 1, data: DollSyncData::Dummy, ..d };
        let f = C2s::DisplayDollSync(dummy_item).encode();
        assert_eq!(f.len(), 3 + 7 + 5);
        match C2s::decode(121, &mut NetReader::new(&f[3..])).expect("decode") {
            C2s::DisplayDollSync(got) => {
                assert_eq!(got.data, DollSyncData::Item(TeItem::default()));
            }
            other => panic!("expected 121, got {:?}", other.msg_id()),
        }
        // The tail is keyed by `command` (`TEDisplayDoll.WriteData`,
        // `TEDisplayDoll.cs:792-812`), not by the port's data variant: a
        // command-2 frame is always one pose byte and a non-2 command is
        // always the 5-byte item triple, even when `data` disagrees.
        let cmd_pose_item = DisplayDollSync {
            command: 2,
            data: DollSyncData::Item(TeItem { kind: 100, prefix: 81, stack: 1 }),
            ..d
        };
        let f = C2s::DisplayDollSync(cmd_pose_item).encode();
        assert_eq!(f.len(), 3 + 7 + 1);
        assert_eq!(f[f.len() - 1], 0);
        match C2s::decode(121, &mut NetReader::new(&f[3..])).expect("decode") {
            C2s::DisplayDollSync(got) => assert_eq!(got.data, DollSyncData::Pose(0)),
            other => panic!("expected 121, got {:?}", other.msg_id()),
        }
        let cmd_item_pose = DisplayDollSync {
            command: 0,
            data: DollSyncData::Pose(3),
            ..d
        };
        let f = C2s::DisplayDollSync(cmd_item_pose).encode();
        assert_eq!(f.len(), 3 + 7 + 5);
        match C2s::decode(121, &mut NetReader::new(&f[3..])).expect("decode") {
            C2s::DisplayDollSync(got) => {
                assert_eq!(got.data, DollSyncData::Item(TeItem::default()));
            }
            other => panic!("expected 121, got {:?}", other.msg_id()),
        }
        // A truncated slot tail must not decode.
        assert!(C2s::decode(121, &mut NetReader::new(&body[..body.len() - 1])).is_none());
    }

    #[test]
    fn w4_f21_tile_entity_interaction_round_trips_both_directions() {
        // `NetMessage.cs:1505-1508`: int entityId + (byte)player. The -1
        // clear (`TileEntity.cs:280`, `Main.cs:17885`) and the open
        // (`TileEntity.cs:285`).
        for entity_id in [-1i32, 42] {
            let t = TileEntityInteraction { entity_id, player_id: 2 };
            let mut body = entity_id.to_le_bytes().to_vec();
            body.push(2);
            let f = C2s::TileEntityInteraction(t).encode();
            assert_eq!(f[2], 122);
            assert_eq!(&f[3..], &body);
            let mut r = NetReader::new(&f[3..]);
            match C2s::decode(f[2], &mut r).expect("decode") {
                C2s::TileEntityInteraction(got) => assert_eq!(got, t),
                other => panic!("expected 122, got {:?}", other.msg_id()),
            }
            assert_eq!(r.remaining(), 0);
            let f = S2c::TileEntityInteraction(t).encode();
            assert_eq!(f[2], 122);
            match S2c::decode(122, &mut NetReader::new(&f[3..])).expect("decode") {
                S2c::TileEntityInteraction(got) => assert_eq!(got, t),
                other => panic!("expected 122, got {:?}", other.msg_id()),
            }
        }
        // A truncated player byte must not decode.
        assert!(C2s::decode(122, &mut NetReader::new(&[42, 0, 0, 0])).is_none());
    }

    #[test]
    fn w4_f21_weapons_rack_try_placing_is_the_89_twin() {
        // `NetMessage.cs:1509-1518` - the exact 89 body under id 123.
        let b = TryPlacingItem {
            x: 12,
            y: 300,
            kind: 3384,
            prefix: 0,
            stack: 1,
        };
        let f123 = C2s::WeaponsRackTryPlacing(b).encode();
        let f89 = C2s::ItemFrameTryPlacing(b).encode();
        assert_eq!(f123[2], 123);
        assert_eq!(f89[2], 89);
        assert_eq!(&f123[3..], &f89[3..]); // identical bodies
        let mut r = NetReader::new(&f123[3..]);
        match C2s::decode(f123[2], &mut r).expect("decode") {
            C2s::WeaponsRackTryPlacing(d) => assert_eq!(d, b),
            other => panic!("expected 123, got {:?}", other.msg_id()),
        }
        assert_eq!(r.remaining(), 0);
        // C2s-only.
        assert!(S2c::decode(123, &mut NetReader::new(&f123[3..])).is_none());
    }

    #[test]
    fn w4_f21_hat_rack_item_sync_round_trips_both_directions() {
        // `NetMessage.cs:1519-1538`: (byte)player + int id + (byte)slot
        // with the dye +2 fold, then WriteItem (ushort type + ushort
        // stack + byte prefix, TEHatRack.cs:380-390).
        for wire_slot in [0u8, 1, 2, 3] {
            let h = HatRackItemSync {
                player_id: 1,
                entity_id: 55,
                wire_slot,
                item: TeItem { kind: 100, prefix: 81, stack: 1 },
            };
            let mut body = vec![1u8];
            body.extend_from_slice(&55i32.to_le_bytes());
            body.push(wire_slot);
            body.extend_from_slice(&100u16.to_le_bytes());
            body.extend_from_slice(&1u16.to_le_bytes());
            body.push(81);
            let f = C2s::HatRackItemSync(h).encode();
            assert_eq!(f[2], 124);
            assert_eq!(&f[3..], &body);
            let mut r = NetReader::new(&f[3..]);
            match C2s::decode(f[2], &mut r).expect("decode") {
                C2s::HatRackItemSync(d) => {
                    assert_eq!(d, h);
                    // The reader's unfold (:4107-4112).
                    assert_eq!(d.is_dye(), wire_slot >= 2);
                    assert_eq!(d.slot_index(), wire_slot % 2);
                }
                other => panic!("expected 124, got {:?}", other.msg_id()),
            }
            assert_eq!(r.remaining(), 0);
            let f = S2c::HatRackItemSync(h).encode();
            assert_eq!(f[2], 124);
            match S2c::decode(124, &mut NetReader::new(&f[3..])).expect("decode") {
                S2c::HatRackItemSync(d) => assert_eq!(d, h),
                other => panic!("expected 124, got {:?}", other.msg_id()),
            }
        }
        // The no-entity fallback (`NetMessage.cs:1535-1536`: int 0 +
        // byte 0) is the same 5 bytes as an air slot — decodes air.
        let fallback = HatRackItemSync {
            player_id: 0,
            entity_id: -1,
            wire_slot: 0,
            item: TeItem::default(),
        };
        let f = C2s::HatRackItemSync(fallback).encode();
        assert_eq!(f.len(), 3 + 6 + 5);
        match C2s::decode(124, &mut NetReader::new(&f[3..])).expect("decode") {
            C2s::HatRackItemSync(d) => assert_eq!(d.item, TeItem::default()),
            other => panic!("expected 124, got {:?}", other.msg_id()),
        }
        // A truncated prefix byte must not decode.
        assert!(C2s::decode(124, &mut NetReader::new(&[1, 55, 0, 0, 0, 0, 100, 0, 1, 0])).is_none());
    }

    #[test]
    fn w4_f21_finished_connecting_is_a_bodyless_join_notice() {
        // `129` has NO writer case — `TrySendData(129, whoAmI)`
        // (`MessageBuffer.cs:989`, the State-3→10 arm) writes only the
        // header; the client reader reads nothing (`:4178-4188`).
        let f = S2c::FinishedConnecting.encode();
        assert_eq!(f[2], 129);
        assert_eq!(f.len(), 3);
        let mut r = NetReader::new(&f[3..]);
        match S2c::decode(f[2], &mut r).expect("decode") {
            S2c::FinishedConnecting => {}
            other => panic!("expected 129, got {:?}", other.msg_id()),
        }
        assert_eq!(r.remaining(), 0);
        // S2c-only.
        assert!(C2s::decode(129, &mut NetReader::new(&[])).is_none());
    }

    #[test]
    fn w4_f21_food_platter_try_placing_is_the_89_twin() {
        // `NetMessage.cs:1578-1587` — the exact 89 body under id 133.
        let b = TryPlacingItem {
            x: 40,
            y: 600,
            kind: 5000,
            prefix: 0,
            stack: 1,
        };
        let f133 = C2s::FoodPlatterTryPlacing(b).encode();
        let f89 = C2s::ItemFrameTryPlacing(b).encode();
        assert_eq!(f133[2], 133);
        assert_eq!(&f133[3..], &f89[3..]); // identical bodies
        let mut r = NetReader::new(&f133[3..]);
        match C2s::decode(f133[2], &mut r).expect("decode") {
            C2s::FoodPlatterTryPlacing(d) => assert_eq!(d, b),
            other => panic!("expected 133, got {:?}", other.msg_id()),
        }
        assert_eq!(r.remaining(), 0);
        // C2s-only.
        assert!(S2c::decode(133, &mut NetReader::new(&f133[3..])).is_none());
    }

    #[test]
    fn w4_f21_client_synced_inventory_is_a_bodyless_default_drop() {
        // `138` — NO writer case (`SendData(138)` at Main.cs:17980 writes
        // a bare frame) and NO reader case: the default arm
        // (`MessageBuffer.cs:4637-4642`) reads nothing.
        let f = C2s::ClientSyncedInventory.encode();
        assert_eq!(f[2], 138);
        assert_eq!(f.len(), 3);
        let mut r = NetReader::new(&f[3..]);
        match C2s::decode(f[2], &mut r).expect("decode") {
            C2s::ClientSyncedInventory => {}
            other => panic!("expected 138, got {:?}", other.msg_id()),
        }
        assert_eq!(r.remaining(), 0);
        // C2s-only.
        assert!(S2c::decode(138, &mut NetReader::new(&[])).is_none());
    }

    #[test]
    fn w4_f21_counts_as_host_round_trips() {
        // `NetMessage.cs:1620-1626`: (byte)player + (number2 == 1f) bool;
        // the join arm sends flag13.ToInt() (`MessageBuffer.cs:934`).
        for flag in [true, false] {
            let c = CountsAsHost { player_id: 3, counts_as_host: flag };
            let f = S2c::CountsAsHost(c).encode();
            assert_eq!(f[2], 139);
            assert_eq!(&f[3..], &[3, u8::from(flag)]);
            let mut r = NetReader::new(&f[3..]);
            match S2c::decode(f[2], &mut r).expect("decode") {
                S2c::CountsAsHost(d) => assert_eq!(d, c),
                other => panic!("expected 139, got {:?}", other.msg_id()),
            }
            assert_eq!(r.remaining(), 0);
        }
        // S2c-only.
        assert!(C2s::decode(139, &mut NetReader::new(&[3, 1])).is_none());
        // A truncated bool must not decode.
        assert!(S2c::decode(139, &mut NetReader::new(&[3])).is_none());
    }

    #[test]
    fn w4_f21_request_quest_effect_is_a_bodyless_client_ask() {
        // `144` has NO writer case — `SendData(144)` (Main.cs:41357, the
        // Stardew dryad bit) writes only the header; the host reader reads
        // nothing, just calls `HaveDryadDoStardewAnimation` (`MessageBuffer.cs:4410-4415`).
        let f = C2s::RequestQuestEffect.encode();
        assert_eq!(f[2], 144);
        assert_eq!(f.len(), 3);
        let mut r = NetReader::new(&f[3..]);
        match C2s::decode(f[2], &mut r).expect("decode") {
            C2s::RequestQuestEffect => {}
            other => panic!("expected 144, got {:?}", other.msg_id()),
        }
        assert_eq!(r.remaining(), 0);
        // C2s-only.
        assert!(S2c::decode(144, &mut NetReader::new(&[])).is_none());
    }

    #[test]
    fn w4_f21_shimmer_items_deprecated_is_censused_dead() {
        // `145` — no writer case, no reader case, zero send sites; the
        // shimmer item sync became 146. Constant + census doc only
        // (neither arm; 24 differs — it has a dead writer arm and an
        // asserting reader, `NetMessage.cs:771-774` /
        // `MessageBuffer.cs:1758-1760`).
        assert_eq!(id::SHIMMER_ITEMS_DEPRECATED, 145);
        assert!(C2s::decode(145, &mut NetReader::new(&[])).is_none());
        assert!(S2c::decode(145, &mut NetReader::new(&[])).is_none());
    }

    #[test]
    fn w4_f21_shimmer_actions_round_trips() {
        // `NetMessage.cs:1647-1659`: (byte)kind; 0 → Vector2, 1 →
        // Vector2 + (int)amount, else nothing.
        let fx = ShimmerAction::Effect { x: 100.5, y: -20.25 };
        let f = S2c::ShimmerAction(fx).encode();
        assert_eq!(f[2], 146);
        let mut body = vec![0u8];
        body.extend_from_slice(&100.5f32.to_le_bytes());
        body.extend_from_slice(&(-20.25f32).to_le_bytes());
        assert_eq!(&f[3..], &body);
        let mut r = NetReader::new(&f[3..]);
        match S2c::decode(f[2], &mut r).expect("decode") {
            S2c::ShimmerAction(d) => assert_eq!(d, fx),
            other => panic!("expected 146, got {:?}", other.msg_id()),
        }
        assert_eq!(r.remaining(), 0);
        // The coin-luck arm (`WorldItem.cs:1716`: the stack rides number4).
        let coin = ShimmerAction::CoinLuck { x: 1.0, y: 2.0, amount: 10000 };
        let f = S2c::ShimmerAction(coin).encode();
        let mut body = vec![1u8];
        body.extend_from_slice(&1.0f32.to_le_bytes());
        body.extend_from_slice(&2.0f32.to_le_bytes());
        body.extend_from_slice(&10000i32.to_le_bytes());
        assert_eq!(&f[3..], &body);
        match S2c::decode(146, &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::ShimmerAction(d) => assert_eq!(d, coin),
            other => panic!("expected 146, got {:?}", other.msg_id()),
        }
        // An unknown kind writes/reads NOTHING after the byte.
        let f = S2c::ShimmerAction(ShimmerAction::Unknown(7)).encode();
        assert_eq!(&f[3..], &[7]);
        match S2c::decode(146, &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::ShimmerAction(d) => assert_eq!(d, ShimmerAction::Unknown(7)),
            other => panic!("expected 146, got {:?}", other.msg_id()),
        }
        // S2c-only.
        assert!(C2s::decode(146, &mut NetReader::new(&[0, 0, 0, 0, 0, 0, 0, 0, 0])).is_none());
        // A truncated coin amount must not decode.
        assert!(S2c::decode(146, &mut NetReader::new(&[1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])).is_none());
    }

    #[test]
    fn w4_f21_item_enemy_lock_deprecated_is_censused_dead() {
        // `148` — no writer case, no reader case, zero send sites; the
        // enemy-grab lock became the 21 bit-3 tail (d98's wave I).
        // Constant + census doc only (neither arm, like 145; 24 differs —
        // dead writer arm + asserting reader).
        assert_eq!(id::ITEM_ENEMY_LOCK_DEPRECATED, 148);
        assert!(C2s::decode(148, &mut NetReader::new(&[])).is_none());
        assert!(S2c::decode(148, &mut NetReader::new(&[])).is_none());
    }

    #[test]
    fn w4_f21_dead_cells_jar_try_placing_is_the_89_twin() {
        // `NetMessage.cs:1665-1674` — the exact 89 body under id 149.
        let b = TryPlacingItem {
            x: 60,
            y: 400,
            kind: 5335,
            prefix: 0,
            stack: 1,
        };
        let f149 = C2s::DeadCellsJarTryPlacing(b).encode();
        let f89 = C2s::ItemFrameTryPlacing(b).encode();
        assert_eq!(f149[2], 149);
        assert_eq!(&f149[3..], &f89[3..]); // identical bodies
        let mut r = NetReader::new(&f149[3..]);
        match C2s::decode(f149[2], &mut r).expect("decode") {
            C2s::DeadCellsJarTryPlacing(d) => assert_eq!(d, b),
            other => panic!("expected 149, got {:?}", other.msg_id()),
        }
        assert_eq!(r.remaining(), 0);
        // C2s-only.
        assert!(S2c::decode(149, &mut NetReader::new(&f149[3..])).is_none());
    }

    #[test]
    fn w4_f21_item_use_sound_round_trips_both_directions() {
        // `NetMessage.cs:1679-1681`: (byte)player only - the sound itself
        // is re-derived from the peer's held item on the client
        // (`MessageBuffer.cs:4503-4511`).
        let f = C2s::ItemUseSound { player_id: 5 }.encode();
        assert_eq!(f[2], 152);
        assert_eq!(&f[3..], &[5]);
        let mut r = NetReader::new(&f[3..]);
        match C2s::decode(f[2], &mut r).expect("decode") {
            C2s::ItemUseSound { player_id } => assert_eq!(player_id, 5),
            other => panic!("expected 152, got {:?}", other.msg_id()),
        }
        assert_eq!(r.remaining(), 0);
        // The host's relay of the peer's use (`MessageBuffer.cs:4492-4513`).
        let f = S2c::ItemUseSound { player_id: 5 }.encode();
        assert_eq!(f[2], 152);
        assert_eq!(&f[3..], &[5]);
        match S2c::decode(152, &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::ItemUseSound { player_id } => assert_eq!(player_id, 5),
            other => panic!("expected 152, got {:?}", other.msg_id()),
        }
        // A missing byte must not decode.
        assert!(C2s::decode(152, &mut NetReader::new(&[])).is_none());
    }


    // ---- S1-I-1 wave B (W4-d89): the 1-16 region census ----




    // ---- S1-I-1 wave B: per-id round trips for the world-sync region ----
    // Same convention as wave A: pin the id byte, the exact C# body bytes
    // (`NetMessage.cs`'s writer arms) and the decode round trip.


    // [merge-P] duplicate fn s1_i_1b_tile_frame_section_round_trips removed (same-scope duplicate; longest implementation kept)



    #[test]
    fn s1_i_1b_tile_picking_round_trips() {
        // `NetMessage.cs:1539-1544`: (byte)player + (short)x + (short)y +
        // (byte)damage.
        let p = TilePicking {
            player_id: 6,
            x: 4220,
            y: 1140,
            damage: 35,
        };
        let mut body = vec![6];
        body.extend_from_slice(&4220i16.to_le_bytes());
        body.extend_from_slice(&1140i16.to_le_bytes());
        body.push(35);
        let c = C2s::TilePicking(p).encode();
        assert_eq!(c[2], 125);
        assert_eq!(&c[3..], &body);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::TilePicking(d) => assert_eq!(d, p),
            other => panic!("expected 125, got {:?}", other.msg_id()),
        }
        let f = S2c::TilePicking(p).encode();
        assert_eq!(f[2], 125);
        let mut r = NetReader::new(&f[3..]);
        match S2c::decode(f[2], &mut r).expect("decode") {
            S2c::TilePicking(d) => assert_eq!(d, p),
            other => panic!("expected 125, got {:?}", other.msg_id()),
        }
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn w4_f21_leashed_anchor_place_item_round_trips() {
        // `NetMessage.cs:1690-1694`: three (short)s — x, y, itemType.
        let b = LeashedAnchorPlaceItem { x: -4, y: 500, item_type: 4765 };
        let mut body = (-4i16).to_le_bytes().to_vec();
        body.extend_from_slice(&500i16.to_le_bytes());
        body.extend_from_slice(&4765i16.to_le_bytes());
        let f = C2s::LeashedAnchorPlaceItem(b).encode();
        assert_eq!(f[2], 156);
        assert_eq!(&f[3..], &body);
        let mut r = NetReader::new(&f[3..]);
        match C2s::decode(f[2], &mut r).expect("decode") {
            C2s::LeashedAnchorPlaceItem(d) => assert_eq!(d, b),
            other => panic!("expected 156, got {:?}", other.msg_id()),
        }
        assert_eq!(r.remaining(), 0);
        // C2s-only.
        assert!(S2c::decode(156, &mut NetReader::new(&body)).is_none());
        // A truncated itemType must not decode.
        assert!(C2s::decode(156, &mut NetReader::new(&body[..5])).is_none());
    }

    #[test]
    fn w4_f21_item_position_round_trips() {
        // `NetMessage.cs:1702-1708`: (short)slot + WriteVector2(position)
        // — no velocity (the section-sweep snap, WorldItem.cs:1864).
        let p = ItemPosition { slot: 399, x: 1234.5, y: -67.25 };
        let mut body = 399i16.to_le_bytes().to_vec();
        body.extend_from_slice(&1234.5f32.to_le_bytes());
        body.extend_from_slice(&(-67.25f32).to_le_bytes());
        let f = S2c::ItemPosition(p).encode();
        assert_eq!(f[2], 160);
        assert_eq!(&f[3..], &body);
        let mut r = NetReader::new(&f[3..]);
        match S2c::decode(f[2], &mut r).expect("decode") {
            S2c::ItemPosition(d) => assert_eq!(d, p),
            other => panic!("expected 160, got {:?}", other.msg_id()),
        }
        assert_eq!(r.remaining(), 0);
        // S2c-only.
        assert!(C2s::decode(160, &mut NetReader::new(&body)).is_none());
        // A truncated y must not decode.
        assert!(S2c::decode(160, &mut NetReader::new(&body[..9])).is_none());
    }

    #[test]
    fn w4_f21_host_token_round_trips() {
        // `NetMessage.cs:1709-1711`: one plain string (text.ToString());
        // the join push sends Netplay.HostToken (`MessageBuffer.cs:275`).
        let token = "a-host-token-123".to_string();
        let f = C2s::HostToken(token.clone()).encode();
        assert_eq!(f[2], 161);
        let mut body = vec![token.len() as u8];
        body.extend_from_slice(token.as_bytes());
        assert_eq!(&f[3..], &body);
        let mut r = NetReader::new(&f[3..]);
        match C2s::decode(f[2], &mut r).expect("decode") {
            C2s::HostToken(d) => assert_eq!(d, token),
            other => panic!("expected 161, got {:?}", other.msg_id()),
        }
        assert_eq!(r.remaining(), 0);
        // The empty token is a bare 0 length byte (the reader's
        // IsNullOrWhiteSpace gate then refuses it, :4474).
        let f = C2s::HostToken(String::new()).encode();
        assert_eq!(&f[3..], &[0]);
        // C2s-only.
        assert!(S2c::decode(161, &mut NetReader::new(&body)).is_none());
        // A truncated payload must not decode.
        assert!(C2s::decode(161, &mut NetReader::new(&[16, b'a'])).is_none());
    }

    #[test]
    fn w4_f21_deprecated_ignore_group_26_44_67_83_are_bare_frames() {
        // `26 Unused26` (`MessageID.cs:62-63`), `44 Unknown44`
        // (`MessageID.cs:99-100`), `67 Unknown67` (`MessageID.cs:147`) and
        // `83 Unused83` (`MessageID.cs:179-180`) share the reader's ignore
        // group with 15/25/93 (`MessageBuffer.cs:4643-4650`): no writer arm,
        // no body, accepted and dropped.
        for (msg, expect_id) in [
            (S2c::Unused26, 26u8),
            (S2c::Unknown44, 44u8),
            (S2c::Unknown67, 67u8),
            (S2c::Unused83, 83u8),
        ] {
            let f = msg.encode();
            assert_eq!(f[2], expect_id);
            assert_eq!(f.len(), 3);
            let mut r = NetReader::new(&f[3..]);
            let d = S2c::decode(f[2], &mut r).expect("decode");
            assert_eq!(d.msg_id(), expect_id);
            assert_eq!(r.remaining(), 0);
        }
    }

    // ---- W4-c27: the entity-state ids — byte-verbatim witnesses ----
    // Each test pins the frame's id byte, the exact C# body bytes
    // (`NetMessage.cs`'s writer arms) and the decode round trip.


    /// W4-c27 SEAL (research/332): the PARKED `sunModY`/`moonModY` offsets
    /// still ride the wire verbatim — the full `short` range round-trips
    /// (`NetMessage.cs:537-542`, both `short`, `Main.cs:1284`/`:1286`), so a
    /// future title-screen-drag sender needs no codec change.
    #[test]
    fn w4_c27_set_time_mod_offsets_ride_the_full_short_range() {
        let t = SetTime {
            day_time: true,
            time: 0,
            sun_mod_y: i16::MIN,
            moon_mod_y: i16::MAX,
        };
        let f = S2c::SetTime(t).encode();
        assert_eq!(f[2], 18);
        // Body: day byte + 4 time bytes, then the two shorts LE.
        assert_eq!(&f[8..12], &[0x00, 0x80, 0xff, 0x7f]);
        match S2c::decode(18, &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::SetTime(d) => assert_eq!(d, t),
            other => panic!("expected 18, got {:?}", other.msg_id()),
    }
    }



    // ---- S1-I-1 wave D94: the projectile family's support ids (2nd half) ----
    // Same convention as wave A: pin the frame's id byte, the exact C# body
    // bytes (`NetMessage.cs`'s writer arms) and both decode round trips.

    #[test]
    fn s1_i_1_d94_heal_player_round_trips() {
        // `NetMessage.cs:1120-1123`: (byte)number + (short)number2 — the
        // Moon Leech Clot's heal (`Projectile.cs:28524`).
        let h = HealPlayer {
            player_id: 2,
            heal: 37,
        };
        let f = S2c::HealPlayer(h).encode();
        assert_eq!(f[2], 66);
        let mut body = vec![2];
        body.extend_from_slice(&37i16.to_le_bytes());
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::HealPlayer(d) => assert_eq!(d, h),
            other => panic!("expected 66, got {:?}", other.msg_id()),
        }
        let c = C2s::HealPlayer(h).encode();
        assert_eq!(c[2], 66);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::HealPlayer(d) => assert_eq!(d, h),
            other => panic!("expected 66, got {:?}", other.msg_id()),
        }
    }

    #[test]
    fn w4_c27_player_zone_round_trips() {
        // `NetMessage.cs:941-952`: (byte)number + zone1..5 + (byte)townNPCs.
        // zone5 bit 0 is ZoneShimmer (`Player.cs:3811-3821`).
        let z = PlayerZone {
            player_id: 6,
            zone1: BitsByte(0b1010_0101),
            zone2: BitsByte(0x0F),
            zone3: BitsByte(0xF0),
            zone4: BitsByte(0x33),
            zone5: BitsByte(0b0000_0001),
            town_npcs: 3,
        };
        let body = [6, 0b1010_0101, 0x0F, 0xF0, 0x33, 0x01, 3];
        let f = S2c::PlayerZone(z).encode();
        assert_eq!(f[2], 36);
        assert_eq!(&f[3..], &body);
        let mut r = NetReader::new(&f[3..]);
        match S2c::decode(f[2], &mut r).expect("decode") {
            S2c::PlayerZone(d) => assert_eq!(d, z),
            other => panic!("expected 36, got {:?}", other.msg_id()),
        }
        assert_eq!(r.remaining(), 0);
        let c = C2s::PlayerZone(z).encode();
        assert_eq!(c[2], 36);
        assert_eq!(&c[3..], &body);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::PlayerZone(d) => assert_eq!(d, z),
            other => panic!("expected 36, got {:?}", other.msg_id()),
        }
        // A truncated townNPCs byte must not decode.
        assert!(C2s::decode(36, &mut NetReader::new(&body[..6])).is_none());
    }

    #[test]
    fn w4_c27_item_anim_round_trips() {
        // `NetMessage.cs:964-969`: (byte)number + itemRotation float +
        // (short)itemAnimation + (short)itemAnimationMax.
        let a = ItemAnim {
            player_id: 2,
            rotation: -1.25,
            animation: 17,
            animation_max: 21,
        };
        let mut body = vec![2u8];
        body.extend_from_slice(&(-1.25f32).to_le_bytes());
        body.extend_from_slice(&17i16.to_le_bytes());
        body.extend_from_slice(&21i16.to_le_bytes());
        let f = S2c::ItemAnim(a).encode();
        assert_eq!(f[2], 41);
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::ItemAnim(d) => assert_eq!(d, a),
            other => panic!("expected 41, got {:?}", other.msg_id()),
        }
        let c = C2s::ItemAnim(a).encode();
        assert_eq!(c[2], 41);
        assert_eq!(&c[3..], &body);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::ItemAnim(d) => assert_eq!(d, a),
            other => panic!("expected 41, got {:?}", other.msg_id()),
        }
        assert!(C2s::decode(41, &mut NetReader::new(&body[..6])).is_none());
    }

    #[test]
    fn s1_i_1_d94_minion_attack_target_round_trips() {
        // `NetMessage.cs:1387-1390`: (byte)number + (short)target; -1 is the
        // no-target default (`Player.cs:3008`).
        let m = MinionAttackTarget {
            player_id: 1,
            npc: -1,
        };
        let f = S2c::MinionAttackTarget(m).encode();
        assert_eq!(f[2], 115);
        let mut body = vec![1];
        body.extend_from_slice(&(-1i16).to_le_bytes());
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::MinionAttackTarget(d) => assert_eq!(d, m),
            other => panic!("expected 115, got {:?}", other.msg_id()),
        }
        let m2 = MinionAttackTarget {
            player_id: 3,
            npc: 199,
        };
        let c = C2s::MinionAttackTarget(m2).encode();
        assert_eq!(c[2], 115);
        let mut body2 = vec![3];
        body2.extend_from_slice(&199i16.to_le_bytes());
        assert_eq!(&c[3..], &body2);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::MinionAttackTarget(d) => assert_eq!(d, m2),
            other => panic!("expected 115, got {:?}", other.msg_id()),
        }
    }



    #[test]
    fn w4_c27_player_buff_pvp_round_trips() {
        // `NetMessage.cs:1050-1054`: (byte)number + (ushort)number2 +
        // (int)number3.
        let b = PlayerBuffPvp {
            player_id: 1,
            buff_type: 400,
            time: 600,
        };
        let mut body = vec![1u8];
        body.extend_from_slice(&400u16.to_le_bytes());
        body.extend_from_slice(&600i32.to_le_bytes());
        let f = S2c::PlayerBuffPvp(b).encode();
        assert_eq!(f[2], 55);
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::PlayerBuffPvp(x) => assert_eq!(x, b),
            other => panic!("expected 55, got {:?}", other.msg_id()),
        }
        let c = C2s::PlayerBuffPvp(b).encode();
        assert_eq!(c[2], 55);
        assert_eq!(&c[3..], &body);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::PlayerBuffPvp(x) => assert_eq!(x, b),
            other => panic!("expected 55, got {:?}", other.msg_id()),
    }
    }


    #[test]
    fn w4_c27_player_stealth_round_trips() {
        // `NetMessage.cs:1210-1217`: (byte)id + the live stealth float.
        let s = PlayerStealth {
            player_id: 2,
            stealth: 0.625,
        };
        let mut body = vec![2u8];
        body.extend_from_slice(&0.625f32.to_le_bytes());
        let f = S2c::PlayerStealth(s).encode();
        assert_eq!(f[2], 84);
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::PlayerStealth(x) => assert_eq!(x, s),
            other => panic!("expected 84, got {:?}", other.msg_id()),
        }
        let c = C2s::PlayerStealth(s).encode();
        assert_eq!(c[2], 84);
        assert_eq!(&c[3..], &body);
        match C2s::decode(c[2], &mut NetReader::new(&c[3..])).expect("decode") {
            C2s::PlayerStealth(x) => assert_eq!(x, s),
            other => panic!("expected 84, got {:?}", other.msg_id()),
    }
    }


    #[test]
    fn s1_i_1_d94_npc_portal_teleport_round_trips() {
        // `NetMessage.cs:1391-1400` (case 100), verbatim field order:
        // (ushort)number (npc slot), (short)number4 (color index), number2
        // (x), number3 (y), WriteVector2(nPC2.velocity) — the velocity is
        // the NPC's live one, deliberately different from the destination
        // so a swapped pair cannot pass. Vanilla sends it only from the host
        // (`PortalHelper.cs:200-203`). C#'s reader has no direction gate
        // (`MessageBuffer.cs:3692-3704`), so a host would apply a
        // client-sent 100 too; the port keeps 100 S2c-only and drops it on
        // the C2s path — a documented port-only hardening (ANALYSIS.md,
        // "TeleportNPCThroughPortal (100) is S2c-only").
        let p = NpcPortalTeleport {
            npc: 300,
            color_index: 5, // owner 2 * 2 + ai[1] 1 (`PortalHelper.cs:181`)
            x: 4096.5,
            y: -128.25,
            velocity_x: 3.5,
            velocity_y: -0.1, // the `ent.velocity.Y = -num * 0.1f` floor
        };
        let f = S2c::NpcPortalTeleport(p).encode();
        assert_eq!(f[2], 100);
        let mut body = Vec::new();
        body.extend_from_slice(&300u16.to_le_bytes());
        body.extend_from_slice(&5i16.to_le_bytes());
        body.extend_from_slice(&4096.5f32.to_le_bytes());
        body.extend_from_slice(&(-128.25f32).to_le_bytes());
        body.extend_from_slice(&3.5f32.to_le_bytes());
        body.extend_from_slice(&(-0.1f32).to_le_bytes());
        assert_eq!(&f[3..], &body);
        match S2c::decode(f[2], &mut NetReader::new(&f[3..])).expect("decode") {
            S2c::NpcPortalTeleport(d) => assert_eq!(d, p),
            other => panic!("expected 100, got {:?}", other.msg_id()),
        }
        // Port-only direction gate (see the header note): the host path
        // rejects 100 instead of applying the C# reader's ungated teleport.
        assert!(C2s::decode(100, &mut NetReader::new(&body)).is_none());
    }

    #[test]
    fn w4_f21_tail_census_this_branch_closes_43_of_44() {
        // The f21 census: MessageID 1-162 vs net.rs + the d89-d100/c27
        // lanes found 44 MISSING ids. 132 PlayLegacySound was already ported
        // by L7-9 (`PlayLegacySound`, both directions) even though the C#
        // `PlayNetSound` helper has zero call sites — this branch adds the
        // other 43: constants for all of them (the dead 24/145/148 are
        // census-doc-only: 24 has a dead writer arm and an asserting reader,
        // `NetMessage.cs:771-774` / `MessageBuffer.cs:1758-1760`; 145/148
        // have neither arm).
        let f21_ids: [u8; 43] = [
            24, 25, 26, 39, 44, 48, 52, 57, 58, 67, 76, 79, 83, 85, 86, 87, 88, 89, 90, 93, 94,
            104, 105, 107, 111, 119, 121, 122, 123, 124, 129, 133, 138, 139, 144, 145, 146, 148,
            149, 152, 156, 160, 161,
        ];
        // The 43-id set must be distinct (a duplicate id would hide a gap).
        let mut sorted_ids = f21_ids.to_vec();
        sorted_ids.sort_unstable();
        sorted_ids.dedup();
        assert_eq!(sorted_ids.len(), f21_ids.len(), "duplicate id in f21_ids");
        // Every f21 id has a constant in `id` (checked via the encode
        // path where a variant exists, and the constant where dead).
        assert_eq!(id::UNUSED_MELEE_STRIKE, 24);
        assert_eq!(id::SHIMMER_ITEMS_DEPRECATED, 145);
        assert_eq!(id::ITEM_ENEMY_LOCK_DEPRECATED, 148);
        // The live ones pin their exact id byte through msg_id(). Each
        // entry is `(expected id, msg_id())`, so a swapped or duplicated
        // mapping inside the 43-id set cannot pass a bare membership test.
        let live_c2s: Vec<(u8, u8)> = vec![
            (39, C2s::ReleaseItemOwnership(ReleaseItemOwnership { slot: 0, force_assign_to_server: false }).msg_id()),
            (48, C2s::LiquidUpdate(LiquidUpdate { x: 0, y: 0, liquid: 0, liquid_type: 0 }).msg_id()),
            (52, C2s::LockAndUnlock(LockAndUnlock { action: 1, x: 0, y: 0 }).msg_id()),
            (58, C2s::InstrumentSound(InstrumentSound { player_id: 0, pitch: 0.0 }).msg_id()),
            (76, C2s::QuestsCountSync(QuestsCountSync { player_id: 0, angler_quests_finished: 0, golfer_score: 0 }).msg_id()),
            (79, C2s::PlaceObject(PlaceObject { x: 0, y: 0, kind: 0, style: 0, alternative: 0, random: 0, direction: true }).msg_id()),
            (85, C2s::QuickStackRequest(QuickStackRequest { slots: vec![], smart_stack: false }).msg_id()),
            (87, C2s::TileEntityPlacement(TileEntityPlacement { x: 0, y: 0, kind: 0 }).msg_id()),
            (89, C2s::ItemFrameTryPlacing(TryPlacingItem { x: 0, y: 0, kind: 0, prefix: 0, stack: 0 }).msg_id()),
            (94, C2s::DevCommands(DevCommands { command: String::new(), number: 0, number2: 0.0, number3: 0.0 }).msg_id()),
            (105, C2s::GemLockToggle(GemLockToggle { x: 0, y: 0, on: false }).msg_id()),
            (111, C2s::ToggleParty.msg_id()),
            (121, C2s::DisplayDollSync(DisplayDollSync { player_id: 0, entity_id: 0, item_index: 0, command: 2, data: DollSyncData::Pose(0) }).msg_id()),
            (122, C2s::TileEntityInteraction(TileEntityInteraction { entity_id: -1, player_id: 0 }).msg_id()),
            (123, C2s::WeaponsRackTryPlacing(TryPlacingItem { x: 0, y: 0, kind: 0, prefix: 0, stack: 0 }).msg_id()),
            (124, C2s::HatRackItemSync(HatRackItemSync { player_id: 0, entity_id: 0, wire_slot: 0, item: TeItem::default() }).msg_id()),
            (133, C2s::FoodPlatterTryPlacing(TryPlacingItem { x: 0, y: 0, kind: 0, prefix: 0, stack: 0 }).msg_id()),
            (138, C2s::ClientSyncedInventory.msg_id()),
            (144, C2s::RequestQuestEffect.msg_id()),
            (149, C2s::DeadCellsJarTryPlacing(TryPlacingItem { x: 0, y: 0, kind: 0, prefix: 0, stack: 0 }).msg_id()),
            (152, C2s::ItemUseSound { player_id: 0 }.msg_id()),
            (156, C2s::LeashedAnchorPlaceItem(LeashedAnchorPlaceItem { x: 0, y: 0, item_type: 0 }).msg_id()),
            (161, C2s::HostToken(String::new()).msg_id()),
        ];
        for &(want, got) in &live_c2s {
            assert_eq!(got, want, "C2s variant maps to the wrong id");
            assert!(f21_ids.contains(&got), "unexpected C2s id {got}");
        }
        let live_s2c: Vec<(u8, u8)> = vec![
            (25, S2c::Unused25.msg_id()),
            (26, S2c::Unused26.msg_id()),
            (44, S2c::Unknown44.msg_id()),
            (67, S2c::Unknown67.msg_id()),
            (83, S2c::Unused83.msg_id()),
            (93, S2c::SocialHandshake.msg_id()),
            (39, S2c::ReleaseItemOwnership(ReleaseItemOwnership { slot: 0, force_assign_to_server: false }).msg_id()),
            (48, S2c::LiquidUpdate(LiquidUpdate { x: 0, y: 0, liquid: 0, liquid_type: 0 }).msg_id()),
            (57, S2c::WorldEvilBytes(WorldEvilBytes { good: 0, evil: 0, blood: 0 }).msg_id()),
            (58, S2c::InstrumentSound(InstrumentSound { player_id: 0, pitch: 0.0 }).msg_id()),
            (76, S2c::QuestsCountSync(QuestsCountSync { player_id: 0, angler_quests_finished: 0, golfer_score: 0 }).msg_id()),
            (79, S2c::PlaceObject(PlaceObject { x: 0, y: 0, kind: 0, style: 0, alternative: 0, random: 0, direction: true }).msg_id()),
            (85, S2c::QuickStackBlocked(QuickStackBlocked { chests: vec![] }).msg_id()),
            (86, S2c::TileEntitySharing(TileEntitySharing { id: 0, record: Vec::new() }).msg_id()),
            (88, S2c::ItemTweaker(ItemTweaker::default()).msg_id()),
            (90, S2c::SpawnInstancedItem(Box::new(ItemState { slot: 0, x: 0.0, y: 0.0, vx: 0.0, vy: 0.0, stack: 0, prefix: 0, kind: 0, shimmered: false, shimmer_time: 0.0, enemy_grab_delay: 0, ownership: 0 })).msg_id()),
            (94, S2c::DevCommands(DevCommands { command: String::new(), number: 0, number2: 0.0, number3: 0.0 }).msg_id()),
            (104, S2c::ShopOverride(ShopOverride { slot: 0, kind: 0, stack: 0, prefix: 0, value: 0, buy_once: false }).msg_id()),
            (107, S2c::SmartText(SmartText { color: Rgb(0, 0, 0), text: NetText::default(), width_limit: 0 }).msg_id()),
            (119, S2c::CombatTextString(CombatTextString { x: 0.0, y: 0.0, color: Rgb(0, 0, 0), text: NetText::default() }).msg_id()),
            (121, S2c::DisplayDollSync(DisplayDollSync { player_id: 0, entity_id: 0, item_index: 0, command: 2, data: DollSyncData::Pose(0) }).msg_id()),
            (122, S2c::TileEntityInteraction(TileEntityInteraction { entity_id: -1, player_id: 0 }).msg_id()),
            (124, S2c::HatRackItemSync(HatRackItemSync { player_id: 0, entity_id: 0, wire_slot: 0, item: TeItem::default() }).msg_id()),
            (129, S2c::FinishedConnecting.msg_id()),
            (139, S2c::CountsAsHost(CountsAsHost { player_id: 0, counts_as_host: false }).msg_id()),
            (146, S2c::ShimmerAction(ShimmerAction::Unknown(0)).msg_id()),
            (152, S2c::ItemUseSound { player_id: 0 }.msg_id()),
            (160, S2c::ItemPosition(ItemPosition { slot: 0, x: 0.0, y: 0.0 }).msg_id()),
        ];
        for &(want, got) in &live_s2c {
            assert_eq!(got, want, "S2c variant maps to the wrong id");
            assert!(f21_ids.contains(&got), "unexpected S2c id {got}");
        }
        // Every id in the 43-id census is covered by a live variant or one
        // of the three dead constants — exact set equality, not membership.
        let mut covered: Vec<u8> = live_c2s.iter().map(|&(want, _)| want).collect();
        covered.extend(live_s2c.iter().map(|&(want, _)| want));
        covered.extend([
            id::UNUSED_MELEE_STRIKE,
            id::SHIMMER_ITEMS_DEPRECATED,
            id::ITEM_ENEMY_LOCK_DEPRECATED,
        ]);
        covered.sort_unstable();
        covered.dedup();
        assert_eq!(covered, sorted_ids, "the census must cover all 43 ids exactly");
        // 132 PlayLegacySound is NOT missing: L7-9 carries the full
        // `NetSoundInfo` body in both directions — pin it with a real body
        // (the old empty-body is_none() only tripped the 11-byte minimum).
        let sound = PlayLegacySound {
            x: 100.5,
            y: -20.25,
            sound_index: 7,
            style: Some(5),
            volume: Some(0.5),
            pitch: Some(-0.25),
        };
        let mut body = Vec::new();
        body.extend_from_slice(&100.5f32.to_le_bytes());
        body.extend_from_slice(&(-20.25f32).to_le_bytes());
        body.extend_from_slice(&7u16.to_le_bytes());
        body.push(0b0000_0111); // style + volume + pitch present
        body.extend_from_slice(&5i32.to_le_bytes());
        body.extend_from_slice(&0.5f32.to_le_bytes());
        body.extend_from_slice(&(-0.25f32).to_le_bytes());
        let c = C2s::PlayLegacySound(sound).encode();
        assert_eq!(c[2], 132);
        assert_eq!(&c[3..], &body);
        match C2s::decode(132, &mut NetReader::new(&c[3..])).expect("decode 132 C2s") {
            C2s::PlayLegacySound(d) => assert_eq!(d, sound),
            other => panic!("expected 132, got {:?}", other.msg_id()),
        }
        let f = S2c::PlayLegacySound(sound).encode();
        assert_eq!(f[2], 132);
        assert_eq!(&f[3..], &body);
        match S2c::decode(132, &mut NetReader::new(&f[3..])).expect("decode 132 S2c") {
            S2c::PlayLegacySound(d) => assert_eq!(d, sound),
            other => panic!("expected 132, got {:?}", other.msg_id()),
        }
    }
}

/// `msg 119 CombatTextString`'s body (`NetMessage.cs:1201-1209`, W4-g50):
/// the 81 twin with a `NetworkText` in place of the int — two floats,
/// `WriteRGB`'s three bytes, then `text.Serialize(writer)`. The client
/// truncates the floats and spawns `CombatText.NewText` with
/// `NetworkText.Deserialize(...).ToString()` at `Rectangle(x, y, 0, 0)`
/// (`MessageBuffer.cs:3327-3334`). The `119` arm has a writer and a
/// client-only reader but zero send sites in 1.4.6.2 (no `SendCombatText`
/// helper exists), so it is dead like `132 PlayLegacySound`.
#[derive(Clone, Debug, PartialEq)]
pub struct CombatTextString {
    pub x: f32,
    pub y: f32,
    pub color: Rgb,
    pub text: NetText,
}

/// `msg 84 PlayerStealth`'s body (`NetMessage.cs:1210-1217`, W4-g50): the
/// player id byte then `Main.player[b3].stealth` as a `float`
/// (`Player.cs:1562`, default 1f). Sent by the stealth-armour update
/// (`Player.cs:25766`-area); the host overrides the id to the sender and
/// relays (`MessageBuffer.cs:3338-3352`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerStealth {
    pub player_id: u8,
    pub stealth: f32,
}


/// `msg 86 TileEntitySharing`'s body (`NetMessage.cs:1216-1225`, W4-g50):
/// `(int)number` (the entity id), `(bool)` present (`TileEntity.TryGet`),
/// then — when present — `TileEntity.Write(writer, result3, networkSend:
/// true)`: the type byte, the position shorts and the extra data, NO id
/// (`TileEntity.cs:188-197`'s network half). The reader removes the entity
/// when absent and re-adds it under the leading id when present
/// (`MessageBuffer.cs:3366-3386`). The record rides as raw bytes — the
/// per-kind shape is `tr_core::tile_entities::TileEntity::read_net`.
/// `record.is_empty()` therefore means "present == false / remove"; a
/// present flag with an empty record is refused at decode (AUDIT 18/a18-222).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TileEntitySharing {
    pub id: i32,
    /// The `networkSend: true` record (type byte + position + extra data);
    /// empty only for the absent/removal shape.
    pub record: Vec<u8>,
}

/// `msg 87 TileEntityPlacement`'s body (`NetMessage.cs:1227-1231`, W4-g50):
/// `(short)number` x, `(short)number2` y, `(byte)number3` the entity type
/// (`TileEntitiesManager.RegisterAll` order, 0..=10). The host places the
/// entity when the cell is in-world and free, then answers with the `86`
/// sharing broadcast (`MessageBuffer.cs:3294-3305`,
/// `TileEntityType.cs:17-20`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TileEntityPlacement {
    pub x: i16,
    pub y: i16,
    pub kind: u8,
}

/// `msg 88 ItemTweaker`'s body (`NetMessage.cs:1245-1300`, W4-g50): the
/// `(short)` item slot, a BitsByte gating seven `Item.inner` stat writes,
/// then — on bit 7 — a second BitsByte gating four more. The fields ride
/// only when their flag is set (the C# `if (bitsByte[i])` arms); an unset
/// field keeps its default and is not written. The reader applies them to
/// `Main.item[slot].inner` (`MessageBuffer.cs:3406-3461`, slot gate
/// `:3406-3410`); the client
/// handler writes the `ItemDrop::inner` fields (`netglue`, W4-g50). The
/// second BitsByte uses bits 2..5 only:
/// `scale`, `ammo`, `useAmmo`, `notAmmo`; bits 0/1 carry nothing in the C#
/// (`NetMessage.cs:1280-1299`, `MessageBuffer.cs:3443-3459`) and the port's
/// old `width`/`height` arms were an invention (AUDIT a14-n13-4 /
/// a14-n14-3 / a14-n19-1).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ItemTweaker {
    pub slot: i16,
    pub flags: BitsByte,
    /// bit 0 — `inner.color.PackedValue` (`uint`).
    pub color: u32,
    /// bit 1 — `inner.damage` (`ushort`).
    pub damage: u16,
    /// bit 2 — `inner.knockBack` (`float`).
    pub knockback: f32,
    /// bit 3 — `inner.useAnimation` (`ushort`).
    pub use_animation: u16,
    /// bit 4 — `inner.useTime` (`ushort`).
    pub use_time: u16,
    /// bit 5 — `inner.shoot` (`short`).
    pub shoot: i16,
    /// bit 6 — `inner.shootSpeed` (`float`).
    pub shoot_speed: f32,
    /// bit 7 — the second BitsByte is present.
    pub flags2: BitsByte,
    /// flags2 bit 2 — `inner.scale` (`float`).
    pub scale: f32,
    /// flags2 bit 3 — `inner.ammo` (`short`).
    pub ammo: i16,
    /// flags2 bit 4 — `inner.useAmmo` (`short`).
    pub use_ammo: i16,
    /// flags2 bit 5 — `inner.notAmmo` (`bool`).
    pub not_ammo: bool,
}

impl ItemTweaker {
    /// `NetMessage.cs:1245-1300`: the slot, the first BitsByte, the gated
    /// fields in bit order, then — on bit 7 — the second BitsByte and its
    /// gated fields.
    fn write_to(&self, w: NetWriter) -> NetWriter {
        let mut w = w.i16(self.slot).bitsbyte(self.flags);
        if self.flags.get(0) {
            w = w.u32(self.color);
        }
        if self.flags.get(1) {
            w = w.u16(self.damage);
        }
        if self.flags.get(2) {
            w = w.f32(self.knockback);
        }
        if self.flags.get(3) {
            w = w.u16(self.use_animation);
        }
        if self.flags.get(4) {
            w = w.u16(self.use_time);
        }
        if self.flags.get(5) {
            w = w.i16(self.shoot);
        }
        if self.flags.get(6) {
            w = w.f32(self.shoot_speed);
        }
        if self.flags.get(7) {
            w = w.bitsbyte(self.flags2);
            if self.flags2.get(2) {
                w = w.f32(self.scale);
            }
            if self.flags2.get(3) {
                w = w.i16(self.ammo);
            }
            if self.flags2.get(4) {
                w = w.i16(self.use_ammo);
            }
            if self.flags2.get(5) {
                w = w.bool(self.not_ammo);
            }
        }
        w
    }

    /// `MessageBuffer.cs:3406-3461`: the slot, the BitsByte, the gated
    /// reads; absent fields keep the default (the C# leaves `inner` alone).
    /// A slot outside `0..=400` breaks before the BitsByte is read
    /// (`:3406-3410`), so it decodes to `None`.
    fn read_from(r: &mut NetReader) -> Option<Self> {
        let slot = r.i16()?;
        if !(0..=400).contains(&slot) {
            return None;
        }
        let flags = r.bitsbyte()?;
        let mut t = Self {
            slot,
            flags,
            ..Default::default()
        };
        if flags.get(0) {
            t.color = r.u32()?;
        }
        if flags.get(1) {
            t.damage = r.u16()?;
        }
        if flags.get(2) {
            t.knockback = r.f32()?;
        }
        if flags.get(3) {
            t.use_animation = r.u16()?;
        }
        if flags.get(4) {
            t.use_time = r.u16()?;
        }
        if flags.get(5) {
            t.shoot = r.i16()?;
        }
        if flags.get(6) {
            t.shoot_speed = r.f32()?;
        }
        if flags.get(7) {
            t.flags2 = r.bitsbyte()?;
            if t.flags2.get(2) {
                t.scale = r.f32()?;
            }
            if t.flags2.get(3) {
                t.ammo = r.i16()?;
            }
            if t.flags2.get(4) {
                t.use_ammo = r.i16()?;
            }
            if t.flags2.get(5) {
                t.not_ammo = r.bool()?;
            }
        }
        Some(t)
    }
}










/// `msg 104 ShopOverride`'s body — the C# 1.4.6.2 **writer** shape
/// (`NetMessage.cs:1417-1424`): `(byte)number` the shop slot,
/// `(short)number2` the item type, the stack as a 4-byte **float**
/// (`writer.Write(((short)number3 < 0) ? 0f : number3);` `:1420`),
/// `(byte)number4` the prefix, `(int)number5` the value, `(byte)number6`
/// the `BitsByte{bit0 buyOnce}` — 13 body bytes.
///
/// The 1.4.6.2 reader (`MessageBuffer.cs:3811-3831`) reads the stack as a
/// 2-byte short (`ReadInt16`, `:3817`, 11 body bytes; no vanilla sender
/// calls `SendData(104)`). The port encoder emits the writer shape and the
/// decoder accepts BOTH shapes by remaining length, so the client rebuilds
/// the open shop's slot (`SetDefaults(type)`, stack, `Prefix(prefix)`,
/// value, buyOnce) when a shop is open and the slot is in range
/// (`MessageBuffer.cs:3821-3829`). Server→client only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShopOverride {
    pub slot: u8,
    pub kind: i16,
    pub stack: i16,
    pub prefix: u8,
    pub value: i32,
    pub buy_once: bool,
}

/// `msg 105 GemLockToggle`'s body (`NetMessage.cs:1425-1429`): `(short)number`
/// x, `(short)number2` y, `(bool)(number3 == 1f)` on. The host runs
/// `WorldGen.ToggleGemLock(x, y, on)` (`MessageBuffer.cs:3736-3741`, the
/// reader is `netMode != 1`-gated); the client sends it after consuming the
/// gem (`Player.cs:32547`/`:32559`). Client→host only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GemLockToggle {
    pub x: i16,
    pub y: i16,
    pub on: bool,
}






/// `msg 107 SmartTextMessage`'s body (`NetMessage.cs:769-774`): the three
/// RGB bytes (`number2`/`number3`/`number4`), the `NetworkText`, then the
/// `(short)number5` width limit. The client runs `Main.NewTextMultiline`
/// (`MessageBuffer.cs:3752-3757`, `Main.cs:64638-64642` — the chat line +
/// the sound-12 cue). Server→client only.
#[derive(Clone, Debug, PartialEq)]
pub struct SmartText {
    pub color: Rgb,
    pub text: NetText,
    pub width_limit: i16,
}













/// `msg 85 QuickStackChests`'s client→host body (`NetMessage.cs:1205-1210`,
/// `QuickStacking.WriteNetInventorySlots`, `QuickStacking.cs:299-306`):
/// `(int)` the slot count, then one `(short)` `PlayerItemSlotID.SlotId` per
/// packed quick-stackable slot, then `(byte)number` the smartStack flag.
/// The host reads it into a scratch `SourceInventory`
/// (`QuickStacking.ReadNetInventory`, `:308-321`) and runs
/// `QuickStackToNearbyChests` (`MessageBuffer.cs:3265`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuickStackRequest {
    /// The `PlayerItemSlotID.SlotId` list (the packed quick-stackable slots).
    pub slots: Vec<i16>,
    /// `smartStack` — the category-aware second pass (`QuickStacking.cs:430`).
    pub smart_stack: bool,
}

/// `msg 85 QuickStackChests`'s host→client body (`NetMessage.cs:1213`,
/// `QuickStacking.WriteBlockedChestList`, `QuickStacking.cs:323-330`):
/// `(int)` the blocked-chest count, then one `(ushort)` chest index per
/// blocked chest. The client runs `IndicateBlockedChests`
/// (`MessageBuffer.cs:3269`, the red pulse over each chest).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuickStackBlocked {
    pub chests: Vec<u16>,
}

/// `msg 94 DevCommands`'s body (`NetMessage.cs:1327-1332`): the command
/// `string` (`text.ToString()`), `(int)number`, `(float)number2`,
/// `(float)number3`. The reader consumes all four fields, then gates on
/// `DebugOptions.enableDebugCommands` (`MessageBuffer.cs:3465-3472`) before
/// the `/showdebug` / `/randomizeprojslots` / `/setserverping` /
/// `/quickload-*` switch (`:3473-3516`). Both directions — the host's
/// `DebugOptions.SyncToJoiningPlayer` push (`DebugOptions.cs:64-72`) and the
/// quickload probe/response relay.
#[derive(Clone, Debug, PartialEq)]
pub struct DevCommands {
    pub command: String,
    pub number: i32,
    pub number2: f32,
    pub number3: f32,
}











/// `msg 139 SetCountsAsHostForGameplay`'s body
/// (`NetMessage.cs:1587-1590`): the player byte and `number2 == 1f` as a
/// bool. The reader stores `Main.countsAsHostForGameplay[id]` when
/// `netMode != 2` (`MessageBuffer.cs:4231-4236`) — the flag gates the
/// host-side gameplay authority for a co-op peer. W4-g51 f21 cross-check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CountsAsHost {
    pub player_id: u8,
    pub counts_as_host: bool,
}

/// `msg 146 ShimmerActions`'s body (`NetMessage.cs:1611-1623`): the kind
/// byte, then kind 0 → `WriteVector2(number2, number3)` (the shimmer FX
/// position); kind 1 → the Vector2 + `(int)number4` (the coin amount).
/// Any other kind writes NOTHING after the byte (the switch has no
/// default). The reader (`MessageBuffer.cs:4313-4325`) mirrors the two
/// arms; unknown kinds read nothing. W4-g51 f21 cross-check.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ShimmerAction {
    /// kind 0 — `WorldItem.ShimmerEffect(position)`
    /// (`MessageBuffer.cs:4316`).
    Effect { x: f32, y: f32 },
    /// kind 1 — `AddCoinLuck(position, amount)` (`:4320-4322`).
    CoinLuck { x: f32, y: f32, amount: i32 },
    /// Any other kind byte — no tail on either side.
    Unknown(u8),
}

/// `msg 160 ItemPosition`'s body (`NetMessage.cs:1702-1708`): the item
/// slot `(short)` then `WriteVector2(worldItem.position)`. The reader
/// (`MessageBuffer.cs:4466-4468`) snaps `Main.item[slot].position` when
/// `netMode != 2` — the section-sweep position correction, no velocity.
/// W4-g51 f21 cross-check.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ItemPosition {
    pub slot: i16,
    pub x: f32,
    pub y: f32,
}

// ---- W4-g51 FINAL: the TE-family bodies (f21 codecs lifted) ----

/// One `(short)type + (byte)prefix + (short)stack` item triple — the shape
/// every tile-entity `WriteExtraData` uses for a non-air slot
/// (`TEItemFrame.cs:42-44` and its five twins). The TryPlacing quadruplet's
/// wire item; the doll/hat-rack `WriteItem` order is STACK BEFORE PREFIX
/// (`write_slot`/`read_slot` below). W4-g51 FINAL (f21's `TeItem`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TeItem {
    pub kind: i16,
    pub prefix: u8,
    pub stack: i16,
}

impl TeItem {
    /// The `WriteItem` single-slot order: `(ushort)type + (ushort)stack +
    /// (byte)prefix` — STACK BEFORE PREFIX, unlike the extra-data triple
    /// (`TEDisplayDoll.cs:758-764`, `TEHatRack.cs:378-388`; the readers
    /// `:766-770` / `:390-394` match).
    fn write_slot(self, w: NetWriter) -> NetWriter {
        w.u16(self.kind as u16).u16(self.stack as u16).u8(self.prefix)
    }
    fn read_slot(r: &mut NetReader) -> Option<Self> {
        Some(Self {
            kind: r.u16()? as i16,
            stack: r.u16()? as i16,
            prefix: r.u8()?,
        })
    }
    /// C#'s `IsAir` (`Item.cs:385-394`): `type <= 0 || stack <= 0`.
    pub fn is_air(self) -> bool {
        self.kind <= 0 || self.stack <= 0

    }
}

/// `msg 89 ItemFrameTryPlacing`'s body (`NetMessage.cs:1297-1306`): the
/// tile as two `(short)`s, the held item's `(short)` type, its prefix
/// byte, and the `(short)` stack (`number5` — always 1 at the send site,
/// `TEItemFrame.cs:150`). The player/slot indices (`number4`/`number3`)
/// select the item on the WRITER side only; they never ride the wire.
/// The 123 WeaponsRack / 133 FoodPlatter / 149 DeadCellsJar twins share
/// this exact shape (`NetMessage.cs:1479-1488`/`:1545-1554`/`:1629-1638`)
/// — f21's byte-equality pin. W4-g51 FINAL.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TryPlacingItem {
    pub x: i16,
    pub y: i16,
    pub kind: i16,
    pub prefix: u8,
    pub stack: i16,
}

/// The doll-sync tail (`TEDisplayDoll.WriteData`, `TEDisplayDoll.cs:780-800`
/// / `WriteDummySync` `:824-833`): command 2 carries the pose byte;
/// commands 0/1/3 carry one item triple from the equip/dye/misc array.
/// The no-entity fallback (`Dummy`) writes a zero pose byte for command 2
/// and `int 0 + byte 0` otherwise — the SAME byte widths as the real
/// shapes (1, and 4+1 = 2+1+2 = 5), so a dummy frame decodes cleanly as
/// `Pose(0)` / an air `TeItem` and the C# reader's `ReadDummySync`
/// (`:835-844`) likewise just consumes and discards. `Dummy` is therefore
/// a writer-side variant; decode always yields the real-doll shapes.
/// W4-g51 FINAL (f21's `DollSyncData`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DollSyncData {
    /// command 2 — the pose byte (`ReadPose`, `:846-849`).
    Pose(u8),
    /// commands 0 (equip) / 1 (dyes) / 3 (misc) — one item triple.
    Item(TeItem),
    /// The no-entity fallback (`WriteDummySync`): command 2 → one zero
    /// byte; else `int 0 + byte 0`. Writer-side only (see above).
    Dummy,
}

/// `msg 121 TEDisplayDollDataSync`'s body (`NetMessage.cs:1458-1474`):
/// `(byte)player + int entityId + (byte)itemIndex + (byte)command`, then
/// the doll's `WriteData(itemIndex, command)` when the entity exists,
/// else `WriteDummySync`. The reader (`MessageBuffer.cs:3920-3941`)
/// forces the player id to the sender on the host and relays.
/// W4-g51 FINAL.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DisplayDollSync {
    pub player_id: u8,
    pub entity_id: i32,
    pub item_index: u8,
    /// 0 equip, 1 dyes, 2 pose, 3 misc (`TEDisplayDoll.cs:782-798`).
    pub command: u8,
    pub data: DollSyncData,
}

/// `msg 122 RequestTileEntityInteraction`'s body
/// (`NetMessage.cs:1475-1478`): the entity `int` id (`-1` = clear the
/// anchor) and the player byte. The host
/// (`MessageBuffer.cs:3942-3977`) forces the player to the sender,
/// refuses an occupied entity (`TileEntity.IsOccupied`) and relays; the
/// client clears or sets the interaction anchor. W4-g51 FINAL.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TileEntityInteraction {
    /// `-1` clears the anchor (`MessageBuffer.cs:3952-3956`).
    pub entity_id: i32,
    pub player_id: u8,
}

/// `msg 124 TEHatRackItemSync`'s body (`NetMessage.cs:1489-1508`):
/// `(byte)player + int entityId + (byte)slot`, where the writer FOLDS the
/// dye flag into the slot (`num4 += 2` when `number4 == 1f`, `:1492-1496`)
/// and the reader UNFOLDS it (`>= 2` → dye, `-2`,
/// `MessageBuffer.cs:4005-4009`). The tail is `TEHatRack.WriteItem`
/// (`TEHatRack.cs:378-388`: ushort type + ushort stack + byte prefix) or
/// the no-entity `int 0 + byte 0` fallback (`:1505-1506`) — again
/// byte-width-identical (5), so the fallback decodes as an air slot.
/// W4-g51 FINAL.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HatRackItemSync {
    pub player_id: u8,
    pub entity_id: i32,
    /// The WIRE slot byte: 0/1 items, 2/3 dyes (the +2 fold).
    pub wire_slot: u8,
    pub item: TeItem,
}

impl HatRackItemSync {
    /// The reader's unfold (`MessageBuffer.cs:4005-4009`): `>= 2` is a
    /// dye slot, the index is `wire_slot - 2`.
    pub fn is_dye(&self) -> bool {
        self.wire_slot >= 2
    }
    pub fn slot_index(&self) -> u8 {
        if self.wire_slot >= 2 {
            self.wire_slot - 2
        } else {
            self.wire_slot
        }
    }
}

/// `msg 156 TELeashedEntityAnchorPlaceItem`'s body
/// (`NetMessage.cs:1654-1658`): three `(short)`s — the anchor tile x, y
/// and the item type. The reader (`MessageBuffer.cs:4439-4449`) builds
/// the `Point16(x, y)`, looks up the `TELeashedEntityAnchorWithItem` and
/// calls `InsertItem(itemType)` (which respawns the leashed entity,
/// `TELeashedEntityAnchorWithItem.cs:32-36`). W4-g51 FINAL.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LeashedAnchorPlaceItem {
    pub x: i16,
    pub y: i16,
    pub item_type: i16,
}

/// `121`'s shared writer (`NetMessage.cs:1458-1474`): the header then the
/// command-keyed tail — `TEDisplayDoll.WriteData` (`TEDisplayDoll.cs:780-800`)
/// for a real doll, `WriteDummySync` (`:824-833`) for the fallback.
/// W4-g51 FINAL (f21's `write_doll_sync`).
fn write_doll_sync(d: &DisplayDollSync, w: NetWriter) -> NetWriter {
    let w = w
        .u8(d.player_id)
        .i32(d.entity_id)
        .u8(d.item_index)
        .u8(d.command);
    // `TEDisplayDoll.WriteData` (`TEDisplayDoll.cs:792-812`) keys the tail
    // on `command == 2`: one pose byte, else the `WriteItem` triple.
    // `WriteDummySync` (`:836-845`) writes the zero shape for the same
    // command (`u8 0` for pose, `i32 0 + u8 0` otherwise); a mismatched
    // port-side `data` falls back to that zero shape.
    if d.command == 2 {
        match d.data {
            DollSyncData::Pose(p) => w.u8(p),
            _ => w.u8(0),
        }
    } else {
        match d.data {
            DollSyncData::Item(i) => i.write_slot(w),
            _ => w.i32(0).u8(0),
        }
    }
}

/// `121`'s shared reader (`MessageBuffer.cs:4023-4044` →
/// `TEDisplayDoll.ReadData` `:802-822` / `ReadDummySync` `:835-844`): the
/// command byte keys the tail; the dummy shapes are byte-width-identical
/// to the real ones, so both decode as the real shapes (see
/// [`DollSyncData`]). W4-g51 FINAL (f21's `read_doll_sync`).
fn read_doll_sync(r: &mut NetReader) -> Option<DisplayDollSync> {
    let player_id = r.u8()?;
    let entity_id = r.i32()?;
    let item_index = r.u8()?;
    let command = r.u8()?;
    let data = if command == 2 {
        DollSyncData::Pose(r.u8()?)
    } else {
        DollSyncData::Item(TeItem::read_slot(r)?)
    };
    Some(DisplayDollSync {
        player_id,
        entity_id,
        item_index,
        command,
        data,
    })
}

/// `ActiveSections.SectionInactiveTime` (`DataStructures/ActiveSections.cs:65`)
/// — the tick window a checked section stays "active" for `IsSectionActive`.
pub const SECTION_INACTIVE_TIME: u32 = 60;

/// `RemoteClient.IsSectionActive`'s predicate (`RemoteClient.cs:220-224`):
/// `TileSectionsCheckTime[x, y] + SectionInactiveTime >= Main.GameUpdateCount`
/// (the C# uint add wraps; `wrapping_add` matches).
pub fn section_active_at(last_check: u32, now: u32) -> bool {
    last_check.wrapping_add(SECTION_INACTIVE_TIME) >= now
}

/// `RemoteClient.SectionRange` over one slot's latch (`RemoteClient.cs:191-218`)
/// — the four-corner test the `SendData(20)` relay arm runs per client
/// (`NetMessage.cs:1712`). Free fn so the fan-out can call it under the slots
/// lock it already holds.
fn slot_section_range(c: &Slot, size: i32, first_x: i32, first_y: i32) -> bool {
    // The four corner offsets, the C#'s i = 0..3 order.
    const CORNERS: [(i32, i32); 4] = [(0, 0), (1, 0), (0, 1), (1, 1)];
    let w = c.sections_w;
    if w <= 0 {
        return false;
    }
    // The C# indexes `TileSections` directly (a negative coordinate throws
    // inside SendData's try) and its array carries an extra, never-written row
    // and column (`RemoteClient.cs:31-33`). The port's latch has no such slack,
    // so an at/past-edge corner must read as absent rather than aliasing into
    // the next row through the flat index.
    let h = (c.sections.len() / w as usize) as i32;
    for (dx, dy) in CORNERS {
        let sx = section_x(first_x + dx * size);
        let sy = section_y(first_y + dy * size);
        if sx < 0 || sy < 0 || sx >= w || sy >= h {
            continue;
        }
        let i = (sy * w + sx) as usize;
        if c.sections.get(i) == Some(&true) {
            return true;
        }
    }
    false
}

/// `RemoteClient.IsSectionActive` over one slot's check-time grid
/// (`RemoteClient.cs:220-224`), under a held slots lock. Coords clamp to
/// `[0, maxSections]` (`ActiveSections.cs:53-56`); an unallocated or
/// out-of-grid slot reads inactive.
fn slot_section_active(c: &Slot, sx: i32, sy: i32, now: u32) -> bool {
    let w = c.sections_w;
    if w <= 0 {
        return false;
    }
    // The C# clamps to `[0, maxSections]` and then reads its extra, never-written
    // row/column (`ActiveSections.cs:53-56`, `RemoteClient.cs:220-224`). The
    // port's grid has no such slack, so a coordinate at/past the edge is absent
    // (inactive) rather than aliasing into the next row via the flat index.
    let h = (c.section_check_time.len() / w as usize) as i32;
    let (sx, sy) = (sx.max(0), sy.max(0));
    if sx >= w || sy >= h {
        return false;
    }
    let i = (sy * w + sx) as usize;
    c.section_check_time
        .get(i)
        .is_some_and(|&t| section_active_at(t, now))
}

/// The entity context the `SendData` relay arms read off `Main.npc[number]` /
/// `Main.projectile[number]` (`NetMessage.cs:1751-1800`). The port keeps the
/// entities beside the server, so the caller passes the two fields the arms
/// need: the culling exemption and the entity's `NetSectionCoordinates`
/// (`NPC.cs:6899` / `Projectile.cs:602` — `GetSectionX((int)position.X >> 4)`).
#[derive(Clone, Copy, Debug)]
pub enum RelayCtx {
    /// `case 28` (`NetMessage.cs:1751-1762`): `nPC5.life <= 0` bypasses the
    /// section filter; otherwise the client's section must be active.
    Strike { dead: bool, section: (i32, i32) },
    /// `case 27` (`NetMessage.cs:1774-1800`): `flag3` (`type == 12 ||
    /// Main.projPet[type] || aiStyle == 11 || netImportant`, `:1777`) bypasses
    /// the section filter. The per-projectile skipped-flag motion rides
    /// `net_proj_sync::ProjSync::note_broadcast` at the same site.
    Projectile {
        ignores_sections: bool,
        section: (i32, i32),
    },
    /// `case 20` (`NetMessage.cs:1712`/`:1817`): the relay filter runs on the
    /// RAW `SendData` arguments — the pre-clamp origin `(number, (int)number2)`
    /// and `(int)Math.Max(number3, number4)` — not the clamped wire body fields
    /// (`SendTileSquare` clamps only its local copies, `NetMessage.cs:549-578`).
    TileSquare {
        size: i32,
        first_x: i32,
        first_y: i32,
    },
}

// ---- S1-I-1 W4-f21: the net-id tail census bodies ----

/// `msg 39 ReleaseItemOwnership`'s body (`NetMessage.cs:948-951`): the item
/// slot `(short)` then `number2 != 0f` as a bool (`forceAssignToServer`).
/// The reader (`MessageBuffer.cs:2232-2255`) releases the reservation when
/// it belongs to the reader's player and calls `FindOwner`; the host may
/// answer with a `22 ItemOwner` re-announcement (`:2251`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReleaseItemOwnership {
    pub slot: i16,
    pub force_assign_to_server: bool,
}

// AUDIT a14-n20-1: the duplicate per-kind `networkSend` codec that used to live
// here (`TileEntityData::write_extra`/`read_extra`) had zero call sites — the
// live `86 TileEntitySharing` path encodes/decodes through
// `tr_core::tile_entities::TileEntity::write_net`/`read_net`
// (`TeData::write_net`, `tile_entities.rs:432-446`), which carries the same
// display-doll/hat-rack/anchor shapes. Removed so the wire shape exists once.

#[cfg(test)]
mod r_l7_9_stream_and_bounds_tests {
    //! R-L7-8 (the oversized `10` section dimensions) and R-L7-9 (the floor
    //! streaming grid).

    use super::*;
    use flate2::write::DeflateEncoder;
    use flate2::Compression;
    use std::io::Write;

    fn deflated(inner: &[u8]) -> Vec<u8> {
        let mut enc = DeflateEncoder::new(Vec::new(), Compression::fast());
        enc.write_all(inner).expect("deflate");
        enc.finish().expect("finish")
    }

    #[test]
    fn r_l7_8_tile_block_rejects_oversized_dimensions_before_allocating() {
        let mut inner = Vec::new();
        inner.extend_from_slice(&0i32.to_le_bytes());
        inner.extend_from_slice(&0i32.to_le_bytes());
        inner.extend_from_slice(&i16::MAX.to_le_bytes());
        inner.extend_from_slice(&i16::MAX.to_le_bytes());
        let blob = deflated(&inner);
        let mut r = NetReader::new(&blob);
        // Without the guard this would request `32767 * 32767` `TileRecord`s
        // (~20 GB); the bound rejects it up front.
        assert!(TileBlock::decode_from(&mut r).is_none());
    }

    #[test]
    fn r_l7_9_the_stream_grid_is_the_csharp_floor_grid() {
        assert_eq!(stream_sections_x(4200), 21);
        assert_eq!(stream_sections_y(1200), 8);
        // Floor, not ceil: 4201 still streams 21 columns (the C#
        // `Main.maxSectionsX = maxTilesX / 200`).
        assert_eq!(stream_sections_x(4201), 21);
        assert_eq!(stream_sections_y(1201), 8);
        // A sub-section test world still streams one section.
        assert_eq!(stream_sections_x(64), 1);
        assert_eq!(stream_sections_y(64), 1);
    }
}
mod w3_codec_wiring_pins {
    //! W3 Task C witnesses (WRITTEN, NOT RUN): the four codec matches carry
    //! the unreachable-pattern deny and no duplicate arms, and the
    //! `TeamChangeUi` port alias is gone (the `TEAM_CHANGE_UI` const stays).
    use super::*;

    fn body_after<'a>(src: &'a str, sig: &str, occ: usize) -> &'a str {
        let mut pos = 0;
        for _ in 0..=occ {
            let i = src[pos..].find(sig).expect("the fn signature");
            pos += i + sig.len();
        }
        let rest = &src[pos..];
        let end = rest.find("\n    }").expect("the fn's closing brace");
        &rest[..end]
    }

    fn duplicate_arms(body: &str) -> Vec<String> {
        let mut seen = std::collections::BTreeMap::new();
        for line in body.lines() {
            if !line.starts_with("            ") || line.starts_with("                ") {
                continue;
            }
            let t = line.trim_start();
            let key = if let Some(r) = t.strip_prefix("Self::") {
                r.split(|c: char| !(c.is_alphanumeric() || c == '_'))
                    .next()
                    .unwrap_or("")
            } else if let Some(r) = t.strip_prefix("id::") {
                r.split(|c: char| !(c.is_alphanumeric() || c == '_'))
                    .next()
                    .unwrap_or("")
            } else {
                continue;
            };
            if key.is_empty() {
                continue;
            }
            *seen.entry(key.to_string()).or_insert(0u32) += 1;
        }
        seen.into_iter()
            .filter(|(_, n)| *n > 1)
            .map(|(k, _)| k)
            .collect()
    }

    #[test]
    fn w3_the_four_codecs_have_no_duplicate_arms() {
        let src = include_str!("net.rs");
        let sig_msg = "pub fn msg_id(&self) -> u8 {";
        let sig_dec = "pub fn decode(msg_id: u8, r: &mut NetReader) -> Option<Self> {";
        let sig_enc = "pub fn encode(&self) -> Vec<u8> {";
        for (sig, occ) in [
            (sig_msg, 0usize),
            (sig_msg, 1),
            (sig_dec, 0),
            (sig_dec, 1),
            (sig_enc, 0),
            (sig_enc, 1),
        ] {
            let body = body_after(src, sig, occ);
            let dups = duplicate_arms(body);
            assert!(
                dups.is_empty(),
                "duplicate arms in `{sig}` occurrence {occ}: {dups:?}"
            );
        }
    }

    #[test]
    fn w3_the_lint_is_denied_and_the_alias_retired() {
        let src = include_str!("net.rs");
        let lint = concat!("#[deny(unreachable", "_patterns)]");
        assert_eq!(
            src.matches(lint).count(),
            6,
            "the two msg_id / decode / encode fns each carry the deny"
        );
        let alias = concat!("Self::TeamChange", "Ui");
        assert!(!src.contains(alias), "the duplicate port alias is retired");
        let angler_msg = concat!("Self::Angler", "QuestFinished => id::ANGLER_QUEST_FINISHED,");
        assert_eq!(src.matches(angler_msg).count(), 1);
        let angler_dec = concat!("id::ANGLER_", "QUEST_FINISHED =>");
        assert_eq!(src.matches(angler_dec).count(), 1);
        // The const alias stays declared for the wire id.
        assert!(src.contains(concat!("pub const TEAM_CHANGE", "_UI: u8 = TEAM_CHANGE_FROM_UI;")));
    }

    fn test_slot() -> Slot {
        Slot {
            state: slot_state::FRESH,
            name: String::new(),
            last_seen: Instant::now(),
            inventory: HashMap::new(),
            sections: Vec::new(),
            sections_w: 0,
            unlocked_biome_torches: false,
            using_biome_torches: false,
            happy_fun_torch_time: false,
            peer_ip: None,
            broadcast: false,
            section_check_time: Vec::new(),
            ate_artisan_bread: false,
            shimmer_unlocks: [false; 7],
            difficulty: 0,
            extra_accessory: false,
            unlocked_super_cart: false,
            enabled_super_cart: false,
            server_info_sent: false,
        }
    }

    /// `Netplay.FindNextOpenClientSlot` (`Netplay.cs:852-862`) — the C#
    /// frees a slot only after `RemoteClient.Reset()` closes the socket,
    /// waits out `_isReading`, clears the buffers and sets `Status = Free`
    /// (`RemoteClient.cs:255-280`). The port's reader teardown removes the
    /// slot only when the outbox is still its own (`Arc::ptr_eq`), removes
    /// `slots` before `clients`, and keeps the outbox as a tombstone until
    /// the host consumes the `Closed` event and acks it (`ack_closed`, c7070);
    /// an id is never reused while old `Frame` events may still be queued.
    #[test]
    fn w4_c0840_release_client_ignores_a_reallocated_id() {
        let slots: Slots = Arc::new(Mutex::new(HashMap::new()));
        let clients: Clients = Arc::new(Mutex::new(HashMap::new()));
        let (tx, rx) = mpsc::sync_channel::<ServerEvent>(4);
        let old = Arc::new(Outbox::new());
        let new = Arc::new(Outbox::new());

        // The timeout sweep removed the old slot; the old outbox is still
        // in `clients`. The old reader exits: the tombstone stays until the
        // host acks the `Closed` it now queues (the sweep already returned
        // the id for game-state cleanup).
        slots.lock().unwrap().insert(1, test_slot());
        clients.lock().unwrap().insert(1, old.clone());
        slots.lock().unwrap().remove(&1);
        assert_eq!(release_client(&slots, &clients, 1, &old), Some(false));
        assert!(
            clients
                .lock()
                .unwrap()
                .get(&1)
                .is_some_and(|o| Arc::ptr_eq(o, &old)),
            "the tombstone blocks reuse until the host acks Closed"
        );
        assert!(slots.lock().unwrap().is_empty());
        let _ = tx.send(ServerEvent::Closed { id: 1 });
        finish_release(&clients, 1);
        assert!(clients.lock().unwrap().is_empty(), "the id is free after the ack");

        // Normal peer EOF: the reader removes the slot, keeps the outbox
        // tombstone while it queues Closed, and the id frees only on the ack.
        slots.lock().unwrap().insert(1, test_slot());
        clients.lock().unwrap().insert(1, old.clone());
        assert_eq!(release_client(&slots, &clients, 1, &old), Some(true));
        assert!(slots.lock().unwrap().get(&1).is_none(), "slot removed first");
        assert!(
            clients
                .lock()
                .unwrap()
                .get(&1)
                .is_some_and(|o| Arc::ptr_eq(o, &old)),
            "the outbox entry stays as a tombstone until Closed is consumed"
        );
        let _ = tx.send(ServerEvent::Closed { id: 1 });
        finish_release(&clients, 1);
        assert!(clients.lock().unwrap().is_empty(), "the id is free after the ack");

        // A stale reader holding the old outbox must not delete a NEW
        // peer's slot/outbox that reused the id.
        slots.lock().unwrap().insert(1, test_slot());
        clients.lock().unwrap().insert(1, new.clone());
        assert_eq!(release_client(&slots, &clients, 1, &old), None);
        assert!(matches!(rx.try_recv(), Ok(ServerEvent::Closed { id: 1 })));
        assert!(matches!(rx.try_recv(), Ok(ServerEvent::Closed { id: 1 })));
        assert!(rx.try_recv().is_err(), "no stale Closed for the new peer");
        assert!(slots.lock().unwrap().contains_key(&1), "the new slot survives");
        assert!(clients.lock().unwrap().contains_key(&1), "the new outbox survives");
    }

    /// The C# server issues one receive only while the per-client buffer
    /// has room (`RemoteClient.ReadBufferFull`, `RemoteClient.cs:67,301-304`:
    /// `ReadBufferFull => RemainingReadBufferLength < ReadBuffer.Length`;
    /// `MessageBuffer.cs:32-38`'s 131070-byte `readBuffer` vs the 1024-byte
    /// socket buffer). The port's bounded event queue makes the reader
    /// block once the game loop falls behind instead of growing without
    /// limit (AUDIT 18/a18-102).
    #[test]
    fn w4_c0840_reader_blocks_when_the_event_queue_is_full() {
        let server = Server::start(0, String::new()).expect("the loopback server");
        let addr = server.addr().to_string();
        let mut sock = TcpStream::connect(&addr).expect("connect");
        let deadline = Instant::now() + Duration::from_secs(5);
        while server.client_count() < 1 && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(server.client_count(), 1, "the peer is registered");
        let frame = C2s::Ping.encode();
        let sent = EVENT_QUEUE_CAPACITY + 8;
        for _ in 0..sent {
            write_frame(&mut sock, &frame).expect("write frame");
        }
        // Wait for the reader to fill the bound and block in `send`. Poll
        // the slot heartbeat instead of a fixed sleep: the reader bumps
        // `last_seen` per read frame and stops once `send` blocks on the full
        // queue (a 300 ms sleep raced under the full suite's parallel load).
        let initial_seen = server
            .slots
            .lock()
            .unwrap()
            .get(&1)
            .map(|s| s.last_seen);
        let fill_deadline = Instant::now() + Duration::from_secs(15);
        let mut last_seen = initial_seen;
        let mut last_change = Instant::now();
        let mut moved = false;
        while Instant::now() < fill_deadline {
            let seen = server.slots.lock().unwrap().get(&1).map(|s| s.last_seen);
            if seen != initial_seen {
                moved = true;
            }
            if seen != last_seen {
                last_seen = seen;
                last_change = Instant::now();
            } else if moved && last_change.elapsed() >= Duration::from_millis(1000) {
                break;
            }
            thread::sleep(Duration::from_millis(2));
        }
        let mut got = 0usize;
        let mut saw_frame = false;
        while let Ok(ev) = server.events.try_recv() {
            got += 1;
            if matches!(ev, ServerEvent::Frame { id: 1, msg: C2s::Ping }) {
                saw_frame = true;
            }
        }
        // The queue had filled to its bound while the reader was blocked; as
        // soon as `try_recv` frees a slot the reader may push its tail, so the
        // race-free invariant is `>= capacity` (the tail completes below).
        assert!(
            got >= EVENT_QUEUE_CAPACITY,
            "the reader filled the bound before blocking (got {got})"
        );
        assert!(got <= sent, "no frame is delivered twice ({got} > {sent})");
        assert!(saw_frame, "the queued events are the peer's pings");
        // Draining the queue lets the blocked reader deliver the tail.
        let tail_deadline = Instant::now() + Duration::from_secs(5);
        while got < sent && Instant::now() < tail_deadline {
            if server
                .events
                .recv_timeout(Duration::from_millis(100))
                .is_ok()
            {
                got += 1;
            }
        }
        assert_eq!(got, sent, "every frame arrives once the queue drains");
    }
}
