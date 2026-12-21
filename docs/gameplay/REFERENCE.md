# Reference build and compatibility

**Evidence for [RFC 0001](../decisions/0001-rust-native-migration.md)** ·
[Scenarios](GAMEPLAY_CONTRACTS.md) · [Current Rust modules](../ARCHITECTURE.md#where-to-look)

The additional comparison here is the retail Windows client and matching
server. Both inspected executables report **1.4.6.2**. The
[official PC notes](https://forums.terraria.org/index.php?threads/terraria-1-4-6-available-now.152563/)
date the patch to December 1, 2026 and identify two useful regression cases:
manual gamepad reach and the search hint after a language change.
The [1.4.6 announcement](https://store.steampowered.com/news/app/105600/view/677389771217043726)
describes small stacks merging into larger ones and changes to spider caves
and spawns. [DROP-01](GAMEPLAY_CONTRACTS.md#drop-01) distinguishes the
visible movement of a stack from the slot that receives the items.

The traces below compare a local decompilation of the 1.4.6.2 client with
Rust at `47feaed`. They describe **code paths, not playtest results**.
Use the retail executables for live checks. Record the build, symbol and
caller because line numbers can move.

## Version markers

| Surface | Terraria for Windows | Terrustaria |
| --- | --- | --- |
| Game | `Main.cs:224–226` declares `curRelease = 329` and `assemblyVersionNumber = 1.4.6.2`. | [`GAME_VERSION`](../../crates/tr-app/src/main.rs) and the [project rules](../../AGENTS.md) still name **1.4.5.8**. |
| World | `WorldFile.SaveFileFormatHeader` (`WorldFile.cs:1187–1191`) writes `329`. | [`.wld` `FORMAT_VERSION`](../../crates/tr-core/src/wld/mod.rs) is `329`. [`.trwld`](../../crates/tr-core/src/save.rs) is a different format. |
| Character | `Player.InternalSavePlayerFile` (`Player.cs:55440–55461`) writes `329`. | [`.plr` `RELEASE`](../../crates/tr-app/src/player_file.rs) is `329`. |
| Greeting | `NetMessage.cs:135` writes `Terraria329`; `MessageBuffer.cs:204` checks it. | [`CONNECT_VERSION`](../../crates/tr-app/src/net.rs) is `Terraria329`. This does not establish wire compatibility. |

The [roadmap](../ROADMAP.md) starts from a **1.4.5.8** audit. S2-7 calls
for a **1.4.6.1** port and comparison. Neither is a 1.4.6.2 result. When
builds disagree, report both and settle the target before changing a test.
Keep historical citations in the [port map](../PORT_MAP.md) with their build.

## Tracing gameplay across engines

| Question | Windows 1.4.6.2 source | Rust entry points |
| --- | --- | --- |
| When does a jump start? | `Main.DoUpdate` (`Main.cs:17279–17295`) handles elapsed time differently by frame-skip mode. `Main.UpdateWorld_Players` (`:18104–18120`) reaches `Player.Update`; `Player.JumpMovement` (`Player.cs:20676`, `:20830`, `:21184–21189`) distinguishes holding from releasing. | [Clock](../../crates/tr-app/src/app/frame.rs), [input sampling](../../crates/tr-app/src/world_sim/player.rs), [player motion](../../crates/tr-app/src/player.rs) |
| Which updates see an edit? | `Main.DoUpdateInWorld_Inner` (`Main.cs:18024–18096`) orders players, spawning, pressure plates, NPCs, projectiles, drops, time, world work, network sync and camera updates, among other phases. | [World phases](../../crates/tr-app/src/app/frame/world.rs), [current frame flow](../ARCHITECTURE.md#frame-flow) |
| Can a torch stay attached? | `WorldGen.CheckTorch` (`WorldGen.cs:87691`) considers nearby supports. `TileLightScanner.ApplyTileLight` (`TileLightScanner.cs:344`) uses tile state and framing for emission. | [Torch checks](../../crates/tr-core/src/torch.rs), [lighting](../../crates/tr-core/src/tile_light/scanner.rs), [sound](../../crates/tr-app/src/audio.rs) |
| Can the player aim and act at the same edge? | `PlayerInput.cs:1345–1365` uses `TileReachCheckSettings.GetWorldRegion` (`TileReachCheckSettings.cs:70`) for manual aim. Item type, zoom and gravity affect the cursor limits. | [Player range](../../crates/tr-app/src/player.rs) and [tool use](../../crates/tr-app/src/world_sim/editing.rs). [Smart cursor](../../crates/tr-app/src/world_sim/smart_cursor.rs) is not proof of manual controller support. |
| When do drops combine? | `WorldItem.TryCombiningIntoNearbyItems` (`WorldItem.cs:157–188`) checks reservations and transfers a quantity. The non-grabbed branch calls it at `:413`, before `MoveInWorld` at `:422`. | [Item update](../../crates/tr-app/src/world_sim/items.rs), [merge rule](../../crates/tr-app/src/item.rs), [boundary case](GAMEPLAY_CONTRACTS.md#drop-01) |
| How do seeds interact? | `WorldGen.cs:305–315,572` distinguishes the combined seed rule from `Main.noSpidersSeed`. Trace spawn gates (`NPC.cs:1680`), world data (`WorldFile.cs:1446,2537,3342–3355`) and world info (`NetMessage.cs:391`). | [Generation](../../crates/tr-core/src/worldgen/pipeline.rs) uses [`no_spiders()`](../../crates/tr-core/src/seeds.rs), [`.wld`](../../crates/tr-core/src/wld/sections/flags.rs) uses `world.no_spiders_seed`, [world info](../../crates/tr-app/src/app/netglue.rs) checks `NO_SPIDER_CAVES` in `micro_seeds`. Check the effective value at each boundary. |
| When does an empty search update? | `UISearchBar.OnActivate` (`UISearchBar.cs:198–201`) forces `SetContents` (`:67–75`) to read the current localized hint. | [Crafting](../../crates/tr-app/src/ui/crafting.rs) looks up `UI.PlayerNameSlot` at draw time. The [Bestiary](../../crates/tr-app/src/ui/bestiary_screen.rs) supplies a string at construction; [`SearchBar::on_activate`](../../crates/tr-app/src/ui/search_bar.rs) reuses `empty_text`. The [draw path](../../crates/tr-app/src/ui/bestiary_screen_draw.rs) reads `display_text`. |

### Control gates

`PlayerInput.cs:1516–1519` clears pressed keys during text entry. After
resetting local controls, `Player.cs:24946–24986` checks chat, sign and
chest editing and `Main.blockInput`. A fullscreen map can pan before
movement controls are cleared. `TriggersSet.CopyInto` (`TriggersSet.cs:782–791`)
copies movement only outside `XBoxGamepadUI` and when `CursorIsBusy` is
false. Either radial menu having positive opacity makes the cursor busy
(`PlayerInput.cs:437–447`).

Rust's [`update_player` and `player_input`](../../crates/tr-app/src/world_sim/player.rs)
cover the map and text editors. The caller notes the absence of a direct
`Main.blockInput` field. Do not infer full gamepad or radial-menu coverage
from a passing keyboard case.

### Random streams

`Main.SwapRandom` (`Main.cs:3416–3424`) derives a named stream from a
session seed and key. [`NamedRngs::stream`](../../crates/tr-app/src/app/rng.rs)
uses the registry's world seed on first access. [`swap_world`](../../crates/tr-app/src/app/mod.rs)
restores the previous registry, including consumed draws. Compare a fresh
start in B and a visit to A before B as different histories. A world seed
alone cannot reproduce a retail session.

### Hardmode

`NPC.DoDeathEvents` (`NPC.cs:80442`) reaches `WorldGen.StartHardmode`
(`WorldGen.cs:32012–32052`). The authority sets the flag first. A worker
converts terrain under `WorldFile.IOLock`; a main-thread follow-up announces
the change and resets server sections. Rust calls from [NPC death](../../crates/tr-app/src/world_sim/npcs.rs)
through [`start_hardmode`](../../crates/tr-app/src/world_sim/growth.rs) to
[`initialize_hard_mode`](../../crates/tr-core/src/spread.rs) inline. The flag
alone cannot certify completion. Measure the inline path before proposing a
worker; define the treatment of overlapping edits, saves and joins first.

### Guest placement

For an ordinary guest placement, [`request_edit`](../../crates/tr-app/src/app/netglue.rs)
sends `C2s::Edit`. The [codec](../../crates/tr-app/src/net.rs) encodes
`TILE_EDIT` (17) and decodes `C2s::TileEdit`. [`host_tile_edit`](../../crates/tr-app/src/app/net_apply.rs)
can force placement past occupancy unless the existing tile should survive.
A local host instead broadcasts an already changed region. Calling the
internal handler alone misses the wire conversion. Neither route proves
the [proposed validation and reconciliation](../architecture/ENGINE.md#one-placement-from-input-to-disk).

### Host shutdown

**Windows.** `Main.HostAndPlay` (`Main.cs:53353–53384`) launches a separate
server. `WorldGen.SaveAndQuit` captures single-player status (`WorldGen.cs:6656`)
for the callback (`:6611–6623`). `Main.DedServ` has its own world write
(`Main.cs:6046–6049`) gated by `Netplay.SaveOnServerExit`, true by default
(`Netplay.cs:101`). `WorldFile.InternalSaveWorld` (`WorldFile.cs:924–978`)
can restore previous bytes if enabled validation fails.

**Rust.** [`start_hosting`](../../crates/tr-app/src/app/clicks.rs) runs the
server in process. The [options menu](../../crates/tr-app/src/ui/ingame_options.rs)
calls [`save_and_quit`](../../crates/tr-app/src/app/saveglue.rs), which
captures the old role and calls `save_world` only for single-player. Its
network branch saves achievements, map and `.plr`. The [autosave clock](../../crates/tr-app/src/app/frame.rs)
can still write a hosted world with the preference off. [Window close](../../crates/tr-app/src/app/loop.rs)
saves settings, not the world.

`l6_2_net_save_and_quit_skips_the_world_write_and_sound` checks the skipped
write, not the state after restart. [SAVE-01](GAMEPLAY_CONTRACTS.md#save-01)
tests the risk. Source inspection alone does not establish lost progress.

## Compatibility is directional

These are independent checks, **not a support matrix of passing results**.
Record the exact producer, consumer, version, direction and missing fields.
Always use disposable copies in isolated save directories.

| Claim under test | Required check | Insufficient evidence |
| --- | --- | --- |
| Native Rust restart | Reopen `.trwld`, the selected character, applicable [sidecars](../../crates/tr-app/src/persist.rs) and [map](../../crates/tr-core/src/map/file.rs) in a new process. Switch character and world to check isolation. | Reading back only the tile array. |
| Retail import | Load matching `.wld` and `.plr` copies into Rust. Compare world sections, inventory, equipment, progression and map data separately. Repeat for each older version claimed. | Accepting a version header or one older fixture. |
| Retail export | For each claimed format, open the Rust output in the matching retail game without Rust sidecars. Check state, save again and reopen. | A Rust writer and Rust reader agreeing with each other. |
| Rust multiplayer | Join a Rust host with a Rust guest, edit, reconnect, restart the host and verify ownership and persistence. Compare the same actions within a separate retail session. | A successful greeting or a rendered remote character. |

Mixed Rust/retail sessions, cross-platform clients and Steam services are
outside the [current scope](../ROADMAP.md#non-goals-updated-2026-11-12).
Using the retail server for comparison does not add a dedicated Rust server
deliverable. Keep binaries, extracted content, private saves and decompiled
sources out of Git.
