//! The `Sign` model — `Sign.ReadSign` (`Sign.cs:24-61`), `Sign.TextSign`
//! (`Sign.cs:63-73`), the tile-origin decode the `46`/`47` messages need
//! (`MessageBuffer.cs:2439-2481`) and the local editor half (W4-f22):
//! `Player.OpenSign`/`CloseSign` (`Player.cs:33862-33871`/`:33848-33860`),
//! the `tileSign` right-click arm (`Player.cs:33003-33034`),
//! `Main.SubmitSignText`/`InputTextSignCancel` (`Main.cs:41774-41784`/
//! `:20097-20106`) and `IngameFancyUI.OpenVirtualKeyboard(1)`
//! (`IngameFancyUI.cs:86-145` — the ctx-1 keyboard, `UI.EnterMessage`,
//! `allowEmpty: false`, **maxLength 1200**).
//!
//! The port stores signs as `World.signs: Vec<Option<WldSign>>` — a sparse
//! mirror of C#'s fixed `Main.sign[0..31999]` array (`Sign.cs:5`): the index
//! IS the C# array slot and `None` is the C# null slot (the helper API lives
//! in `tr-core/wld/sections/signs.rs`). Slots are stable: `Sign.KillSign`
//! (`Sign.cs:13-22`) and `Sign.TextSign`'s dead-tile arm (`:63-68`) null the
//! slot in place and `Sign.ReadSign` (`:36-58`) claims the FIRST null slot;
//! the slot index is the wire identity of messages 46/47
//! (`MessageBuffer.cs:2439-2481`) and of `Player.sign`/`Main.signHover`.
//! The sign editor is ported (W4-f22 + A10-0068): the ctx-1 virtual keyboard
//! on `Main.screenHeight > 700` (`UIVirtualKeyboard.CanDisplay(1)`,
//! `UIVirtualKeyboard.cs:1126-1133`) and the inline `Main.InputTextSign`
//! editor (`Main.cs:20062-20079`) below that, plus the open/close latch
//! and its menu cues (W4-e10 gap census: `OpenSign`/`CloseSign`
//! `Player.cs:33848-33871`, the `:33867`/`:33857` sites): the message layer,
//! the Escape chain and the per-tick range close all ride them.
//! `Main.editSign` is exactly `App::sign_editing` — the sign keyboard
//! session OR the short-screen inline editor (`App::sign_inline`).
//!
//! C# semantics preserved (audit4 c21259/c21260; p00077/p00808 fixes kept):
//! `find_or_create` returns the slot id and allocates the first null slot;
//! `text_sign` nulls the slot in place on a dead tile; `kill_sign` nulls in
//! place without shifting any other slot (`kill_broken_sign_record` needs no
//! index remap — `Player.sign` keeps its slot and `sign_tick` closes on the
//! now-null slot).

use crate::app::App;
use tr_core::wld::sections::signs as store;
use tr_core::wld::sections::WldSign;
use tr_core::World;

use crate::app::flow::KeyboardTail;
use crate::ui::keyboard::{Context, Request};

/// `Main.sign[0..31999]` (`Sign.cs:5`, `Main.cs:1736`): the array size
/// the `47` range check uses (`MessageBuffer.cs:2459`).
pub(crate) const MAX_SIGNS: i16 = 32_000;

/// `Main.tileSign` (`Main.cs:10367-10370`): the tile kinds a sign text may sit
/// on — 55 Sign, 85 Tombstones, 425 Announcement Box, 573 Tattered Wood Sign
/// (the same set as `wld/sections/signs.rs`'s private copy). The arrow signs
/// 510/511 are NOT in the set (the C# never flags them) — they place through
/// the same registry route but carry no sign record.
fn is_sign_tile(kind: u16) -> bool {
    matches!(kind, 55 | 85 | 425 | 573)
}

/// `Sign.ReadSign`'s origin decode (`Sign.cs:26-35`): the tile's frame picks
/// the top-left the record is stored at. `None` when the tile is not a sign
/// (the C#'s `!Main.tileSign[...] → KillSign, -1`).
pub(crate) fn origin(world: &World, i: i32, j: i32) -> Option<(i32, i32)> {
    let t = world.tile(i, j)?;
    let fx = t.frame_x / 18;
    let fy = t.frame_y / 18;
    let x = i - (fx % 2) as i32;
    let y = j - fy as i32;
    let origin = world.tile(x, y)?;
    // `Sign.cs:31` tests only `Main.tileSign[type]` — there is no
    // `active()` here (an inactive-but-typed cell still counts).
    is_sign_tile(origin.kind).then_some((x, y))
}

/// `Sign.ReadSign`'s slot lookup plus its create-if-missing arm
/// (`Sign.cs:36-58`): the slot id of the record at the coords, creating one
/// with an empty text in the FIRST null slot when absent (`Sign.cs:47-58`).
/// `None` when the 32000 slots are full (`l < 32000` failing).
pub(crate) fn find_or_create(signs: &mut Vec<Option<WldSign>>, x: i32, y: i32) -> Option<usize> {
    if let Some(i) = store::find_slot(signs, x, y) {
        return Some(i);
    }
    let i = store::alloc_slot(signs)?;
    signs[i] = Some(WldSign {
        text: String::new(),
        x,
        y,
    });
    Some(i)
}

/// `Sign.TextSign` (`Sign.cs:63-73`): a dead or non-sign tile nulls the slot
/// IN PLACE (`Main.sign[i] = null`); otherwise the text lands in slot `idx`.
/// Returns `true` when the text landed and `false` when the dead-tile arm
/// nulled the record. The caller keeps its `Player.sign` slot: the next
/// `sign_tick` sees the null slot and runs `CloseSign()` (`Player.cs:27697-
/// 27712`), exactly like the C#.
pub(crate) fn text_sign(world: &mut World, idx: usize, x: i32, y: i32, text: String) -> bool {
    if idx >= MAX_SIGNS as usize {
        return false; // `Main.sign[i]` only has 32000 slots (`Sign.cs:5`)
    }
    let live = world
        .tile(x, y)
        .is_some_and(|t| t.active() && is_sign_tile(t.kind));
    if !live {
        if idx < world.signs.len() {
            world.signs[idx] = None;
            store::trim(&mut world.signs);
        }
        return false;
    }
    store::set_slot(&mut world.signs, idx, WldSign { text, x, y });
    true
}

/// `IngameUIWindows.CloseAll(quiet: true)` (`IngameUIWindows.cs:10-70`) —
/// the port's live windows: the fullscreen map (`:12-19`), the options
/// window (`:24-27` — `IngameOptions.Close(quiet)`), the fancy-UI bestiary
/// (`:28-31`), the capture manager (`:32` — `CaptureManager.Active = false`),
/// the talk latch + the chat text (`:33-41`), the sign close (`:43` —
/// `Main.LocalPlayer.CloseSign(quiet)`), the hair window (`:44` —
/// `Main.CancelHairWindow(quiet)`), the chest (`:50-57`), the inventory
/// (`:58-65`), the shop index (`:66` — `Main.SetNPCShopIndex(0)`) + the
/// crafting panel (`:68`). The clothes/building/tile-entity windows have no
/// port state (A5-C0489: the options + capture arms were missing here while
/// the twin `App::close_all_ingame_windows` already had them).
pub(crate) fn close_all_windows_quiet(app: &mut App) {
    if let Some(m) = app.map.as_mut() {
        m.set_open(false);
    }
    // `:24-27` — `if (Main.ingameOptionsWindow) IngameOptions.Close(quiet)`:
    // only when the key-rebind grab is idle (`Main.setKey == -1`, the port's
    // `controls.listening.is_none()`, `IngameOptions.cs:99-111`); quiet
    // suppresses the sound 11 but `Main.SaveSettings()` still runs.
    if app.ingame_options.open && app.ingame_options.controls.listening.is_none() {
        app.ingame_options.close();
        let _ = app.settings.save();
    }
    // `IngameFancyUI.Close(quiet)` → `SetState(null)` → `Deactivate` → `OnDeactivate` (A08-0165).
    app.bestiary_ui.search.on_deactivate();
    app.bestiary_open = false;
    // `:32` — `CaptureManager.Instance.Active = false`: the setter's own
    // `ToggleCamera(false)` active-edge cue (sound 11) is NOT gated by
    // `quiet` in C# (`CaptureManager.cs:29-42`, `CaptureInterface.cs`
    // `ToggleCamera`), so the returned cue plays when capture was active.
    if let Some(cue) = app.capture.set_active(false) {
        app.audio.play_menu(cue);
    }
    // `:33-42` — `if (talkNPC >= 0) SetTalkNPC(-1)`: the seam resets the
    // `NotInShop` shopping settings (`Player.cs:4371-4374`), not a bare latch.
    if app.talk_npc.is_some() {
        app.set_talk_npc(None);
    }
    app.npc_chat_text.clear(); // `:37`
    // `:43` — `Main.LocalPlayer.CloseSign(quiet)`: the open sign clears
    // (index, editor latch, chat text) with NO sound 11 under quiet.
    close_sign(app, true);
    // `:44` — `Main.CancelHairWindow(quiet)`: STRICTLY quiet, and BEFORE the
    // shop reset (`:66`), so `close_shop`'s non-quiet hair cancel is a no-op
    // (the window is already closed, the C# `npcShop != 0` gate).
    crate::hair_window::cancel(app, true);
    // The chest arm (`:50-57`): the C# sets `chest = -1` BARE (no
    // stackSplit, no cue under quiet) — the sync snapshot catches up on
    // the next `tick_open`.
    if let Some(p) = app.player.as_mut() {
        p.chest = -1;
    }
    app.inventory_open = false;
    app.close_shop(); // `:66` — `Main.SetNPCShopIndex(0)`'s port mapping
    app.crafting_open = false;
}

/// `Sign.KillSign` (`Sign.cs:13-22`): every record at the coords is nulled IN
/// PLACE — the slots stay, nobody shifts.
pub(crate) fn kill_sign(signs: &mut Vec<Option<WldSign>>, x: i32, y: i32) {
    store::kill_at(signs, x, y);
}

/// The lazy kill-on-break record sweep (`WorldGen.CheckSign`'s destroy
/// tail, `WorldGen.cs:44124-44127` — `if (type != 395) Sign.KillSign(num7,
/// num8)`): a broken sign tile loses its record at the object's ORIGIN.
/// `CheckSign` is the break handler for 55/85/395/425/510/511/573
/// (`WorldGen.cs:87355-87362`): the arrow signs 510/511 share it (and the
/// `type != 395` kill) even though they are not `tileSign` kinds, while the
/// 395 item frame skips `KillSign`. The port has no `CheckSign` cascade arm
/// (the remaining cells float — the pre-existing deviation), so the sweep is
/// LAZY: the hit cell's pre-kill frames decode the origin
/// (`WorldGen.cs:44011-44016` — `frameX/18 % 2`, `frameY/18 % 2`, the same
/// decode `Sign.ReadSign` uses for the 2x2 sign) and `Sign.KillSign` runs
/// there.
///
/// The C# nulls the slot in place (`Sign.KillSign`, `Sign.cs:13-22`), so the
/// slots are STABLE: `Player.sign` and `signHover` keep their numeric slot
/// and need no remap. A killed open slot reads `None` on the next `sign_tick`
/// (`Player.cs:27697-27712` — `sign == null -> CloseSign`), which also kills
/// the keyboard through the `Main.editSign` gate (`Player.cs:27713-27723`);
/// a killed hover resolves to no text in the hover tooltip.
pub(crate) fn kill_broken_sign_record(
    app: &mut App,
    kind: u16,
    x: i32,
    y: i32,
    frame_x: i16,
    frame_y: i16,
) {
    // `WorldGen.cs:87355-87362` — the `CheckSign` caller set: 55/85/395/
    // 425/510/511/573. The arrow signs 510/511 share the handler (and the
    // destroy tail's kill) even though they are not `tileSign` kinds.
    if !matches!(kind, 55 | 85 | 395 | 425 | 510 | 511 | 573) {
        return;
    }
    // The 395 item frame shares `CheckSign` but `type != 395` skips
    // `Sign.KillSign` (`WorldGen.cs:44124-44127`).
    if kind == 395 {
        return;
    }
    let ox = x - i32::from(frame_x) / 18 % 2;
    let oy = y - i32::from(frame_y) / 18 % 2;
    kill_sign(&mut app.world.signs, ox, oy); // `:44126`
}

/// `Sign.ReadSign` (`Sign.cs:24-60`): the frame decode picks the top-left,
/// a non-sign origin kills the record and answers -1, the slot scan finds
/// the record, and `CreateIfMissing` claims the first free slot with an
/// empty text. -1 when the store is full.
pub(crate) fn read_sign(world: &mut World, i: i32, j: i32, create_if_missing: bool) -> i32 {
    let Some(t) = world.tile(i, j) else {
        return -1;
    };
    let (fx, fy) = (t.frame_x / 18, t.frame_y / 18);
    let (ox, oy) = (i - (fx % 2) as i32, j - fy as i32);
    // `Sign.cs:30`: only the tile TYPE is tested, never `.active()`.
    let sign_tile = world.tile(ox, oy).is_some_and(|t| is_sign_tile(t.kind));
    if !sign_tile {
        kill_sign(&mut world.signs, ox, oy); // `:30-34`
        return -1;
    }
    if let Some(idx) = store::find_slot(&world.signs, ox, oy) {
        return idx as i32; // `:36-43`
    }
    if create_if_missing {
        if let Some(idx) = find_or_create(&mut world.signs, ox, oy) {
            return idx as i32; // `:44-58`
        }
    }
    -1
}

/// `Player.OpenSign` (`Player.cs:33862-33871`): `IngameUIWindows.CloseAll
/// (quiet: true)` first (the fullscreen map, the options window, the
/// capture manager, the bestiary and the talk latch all ride
/// [`close_all_windows_quiet`]), then for `s >= 0` sound 10, the index latch
/// and `Main.npcChatText = Main.sign[s].text` (the read display).
pub(crate) fn open_sign(app: &mut App, s: i32) {
    // `IngameUIWindows.CloseAll(quiet: true)` — the W4-e10 pieces (fullscreen
    // map, bestiary, talk latch + chat text, chest, inventory, shop index,
    // crafting panel) plus the W4-f22/C0489 pieces (options window close,
    // capture deactivation).
    close_all_windows_quiet(app);
    // The W4-f22 piece of the same C# close that still lives outside it: the
    // emotes wheel.
    app.emotes.close();
    app.bestiary_selected = None;
    if s >= 0 {
        crate::chest::play_menu_sound(app, 10); // `:33867`
        if let Some(p) = app.player.as_mut() {
            p.sign = s; // `:33868`
        }
        app.npc_chat_text = store::get(&app.world.signs, s as usize)
            .map(|r| r.text.clone())
            .unwrap_or_default(); // `:33869`
    }
}

/// `Player.CloseSign` (`Player.cs:33848-33860`): with a sign open, the index
/// clears, `Main.editSign = false` (the port's sign keyboard session closes
/// — the `Player.cs:27713-27723` gate's shape), `npcChatText` empties and
/// sound 11 plays unless `quiet`.
pub(crate) fn close_sign(app: &mut App, quiet: bool) {
    let open = app.player.as_ref().is_some_and(|p| p.sign > -1);
    if !open {
        return;
    }
    if let Some(p) = app.player.as_mut() {
        p.sign = -1; // `:33852`
    }
    if app.sign_editing() {
        app.front = None; // `:33853` — `Main.editSign = false`
        app.sign_inline = None; // the short-screen inline editor is the flag too
    }
    app.npc_chat_text.clear(); // `:33854`
    if !quiet {
        crate::chest::play_menu_sound(app, 11); // `:33857`
    }
}

/// The `Main.tileSign` right-click arm (`Player.cs:33003-33034`, inside
/// `TileInteractionsUse`): every active `Main.tileSign` tile in
/// `TileReachCheckSettings.Simple` reach consumes the click (`flag2 = true`,
/// `:33005`) — the arm is reached only through `LookForTileInteractions`'
/// `IsInTileInteractionRange(..., Simple)` (`:32257-32261`) and
/// `TileInteractionsCheck`'s `.active()` gate (`:32332-32336`). A
/// re-click on the OPEN sign closes it (`:33007-33011`); otherwise single
/// player opens `Sign.ReadSign`'s record (`:33016`) and the MP client
/// asks the host with `46` at the frame-decoded origin (`:33020-33031`).
/// The host resolves locally — the C#'s `46 -> 47` buffer-256 loopback's
/// net effect (the port has no self-loopback, the chest `31` precedent).
pub(crate) fn try_open_sign_at_cursor(app: &mut App, world_pos: glam::Vec2) -> bool {
    let x = (world_pos.x / tr_core::TILE_PX).floor() as i32;
    let y = (world_pos.y / tr_core::TILE_PX).floor() as i32;
    let Some(t) = app.world.tile(x, y) else {
        return false;
    };
    // `TileInteractionsCheck` (`:32332-32336`): the sign arm runs only for
    // an ACTIVE tile; `:33003` then gates on `Main.tileSign[type]`.
    if !t.active() || !is_sign_tile(t.kind) {
        return false;
    }
    // The frame decode copies out before the mutable `read_sign` borrow.
    let (fx, fy) = (t.frame_x / 18, t.frame_y / 18);
    // `LookForTileInteractions` (`:32257-32261`): the arm runs only inside
    // `IsInTileInteractionRange(..., TileReachCheckSettings.Simple)`.
    if !app
        .player
        .as_ref()
        .is_some_and(|p| in_simple_tile_reach(p, x, y))
    {
        return false;
    }
    let current = app.player.as_ref().map_or(-1, |p| p.sign);
    if current >= 0 && read_sign(&mut app.world, x, y, false) == current {
        close_sign(app, false); // `:33009`
        return true;
    }
    if let crate::app::NetRole::Client(client) = &app.net {
        // `:33020-33031` — the origin decode (the `while num40 > 1` loop is
        // `fx % 2`) and the `46` request.
        let (ox, oy) = (x - (fx % 2) as i32, y - fy as i32);
        // `:33028` — `Main.tileSign[type]` only (no `.active()` gate on the
        // origin cell itself).
        if app.world.tile(ox, oy).is_some_and(|o| is_sign_tile(o.kind)) {
            client.send(&crate::net::C2s::SignRequest(crate::net::SignRequest {
                x: ox as i16,
                y: oy as i16,
            })); // `:33030`
        }
        return true;
    }
    let idx = read_sign(&mut app.world, x, y, true); // `:33016`
    open_sign(app, idx);
    true
}

/// `UIVirtualKeyboard.CanDisplay(1)` (`UIVirtualKeyboard.cs:1126-1133`,
/// via `IngameFancyUI.CanShowVirtualKeyboard`, `IngameFancyUI.cs:81-84`):
/// the ctx-1 sign keyboard is shown only when `Main.screenHeight > 700`.
/// `screen_height` is the logical `Main.screenHeight` (`App::hud_screen_size`).
pub(crate) fn can_show_sign_keyboard_height(screen_height: f32) -> bool {
    screen_height > 700.0
}

/// The port's `CanShowVirtualKeyboard(1)` over the live logical screen.
pub(crate) fn can_show_sign_keyboard(app: &App) -> bool {
    can_show_sign_keyboard_height(app.hud_screen_size().1)
}

/// `Main.InputTextSign`'s inline editor state (`Main.cs:20062-20079`) — the
/// short-screen fallback when `CanShowVirtualKeyboard(1)` is false: no
/// `UIVirtualKeyboard` state exists, `Main.editSign` stays true (the port's
/// `App::sign_inline.is_some()`) and the dialog edits `Main.npcChatText`
/// directly (`Main.GetInputText(npcChatText, allowMultiLine: true)`).
#[derive(Default)]
pub(crate) struct InlineSignEdit {
    /// `Main.backSpaceRate`/`backSpaceCount` (`Main.cs:1949-1951`, driven at
    /// `:20369-20387`) — the held-Backspace machine.
    pub(crate) repeat: crate::ui::keyboard::BackspaceRepeat,
    /// `oldInputText.IsKeyDown(Keys.Back)` (`Main.cs:20369`) — the previous
    /// pass's held state.
    pub(crate) held: bool,
}

/// `IngameFancyUI.OpenVirtualKeyboard(1)` (`IngameFancyUI.cs:86-145`):
/// `ClearChat` (`:53-57` — the player chat closes), sound 12 (`:90`),
/// `Main.editSign = true` (`:95`) and, when `CanShowVirtualKeyboard(1)`
/// holds (`screenHeight > 700`, `:129-132`), the ctx-1 keyboard with the
/// `UI.EnterMessage` label, the sign text prefill, `allowEmpty: false` and
/// **`maxLength: 1200`** (`:145` — NOT 500; the census pin). On short
/// screens the C# returns before mounting the keyboard and `Main.Update`
/// runs the inline `Main.InputTextSign` editor (`Main.cs:20062-20079`) —
/// the port's `App::sign_inline`. A10-0068.
pub(crate) fn open_sign_keyboard(app: &mut App) {
    app.chat.open = false; // `ClearChat` -> `Main.ClosePlayerChat`
    app.chat.text.clear();
    crate::chest::play_menu_sound(app, 12); // `:90`
    if !can_show_sign_keyboard(app) {
        // `IngameFancyUI.cs:94-95` sets `Main.editSign = true` for ctx 1
        // BEFORE the `:129-131` return; no keyboard state is mounted, the
        // inline `Main.InputTextSign` path owns the edit.
        app.sign_inline = Some(InlineSignEdit::default());
        return;
    }
    app.sign_inline = None;
    let initial = app.npc_chat_text.clone(); // `:137` — `Main.npcChatText`
    app.open_keyboard_with_tail(
        Request {
            label: crate::ui::keyboard::enter_message(), // `:96`
            initial,
            allow_empty: false,
            max_length: SIGN_MAX_TEXT_LENGTH,
            context: Context::Sign,
        },
        None,
        KeyboardTail::SignEdit,
    );
}

/// The sign keyboard's `SetTextMaxLength` argument (`IngameFancyUI.cs:145`
/// — the literal `1200`; the ctor default 20 is the chest/text contexts').
pub(crate) const SIGN_MAX_TEXT_LENGTH: usize = 1200;

/// `Main.SubmitSignText` (`Main.cs:41774-41784`) + the submit closure's
/// `IngameFancyUI.Close(quiet: true)` (`IngameFancyUI.cs:137-140`): sound
/// 12, `Sign.TextSign(player.sign, Main.npcChatText)`, `editSign = false`,
/// and the netMode-1 client sends `47` with the sign index (`number2/3`
/// default 0 — the sender byte 0, flags 0). `text` is the live keyboard
/// text — `CopyTextToSign`'s per-tick `npcChatText` sync
/// (`UIVirtualKeyboard.cs:1049-1059`); the closure ignores its trimmed
/// argument, so the untrimmed text lands.
pub(crate) fn submit_sign_text(app: &mut App, text: &str) {
    crate::chest::play_menu_sound(app, 12); // `:41776`
    let idx = app.player.as_ref().map_or(-1, |p| p.sign);
    let coords = if idx >= 0 {
        store::get(&app.world.signs, idx as usize).map(|s| (s.x, s.y))
    } else {
        None
    };
    let Some((x, y)) = coords else {
        app.front = None; // the editor closes even without a record
        app.sign_inline = None;
        return;
    };
    // `Sign.TextSign` (`Sign.cs:63-73`) nulls the slot in place on a dead
    // tile; `Player.sign` keeps its slot (the C# never rewrites it), so the
    // next `sign_tick` sees the null slot and runs `CloseSign()`.
    text_sign(&mut app.world, idx as usize, x, y, text.to_string()); // `:41778`
    app.front = None; // `:41779` + `Close(quiet: true)`
    app.sign_inline = None;
    if let crate::app::NetRole::Client(client) = &app.net {
        client.send(&crate::net::C2s::SignData(crate::net::SignData {
            sign: idx as i16,
            x: x as i16,
            y: y as i16,
            text: text.to_string(),
            sender: 0, // `SendData(47, -1, -1, null, num)` — number2 = 0
            flags: 0,
        })); // `:41782`
    }
}

/// `Main.InputTextSignCancel` (`Main.cs:20097-20106`) + the cancel closure's
/// `IngameFancyUI.Close(quiet: true)` (`IngameFancyUI.cs:141-144`):
/// `editSign = false`, `CacheCanceledInput(1)` parks the LIVE text in
/// `_cancelCacheSign` (`UIVirtualKeyboard.cs:1135-1141` — the restore key's
/// source), then `npcChatText` re-reads the stored sign text. `live_text`
/// is the keyboard's text at the cancel (the `npcChatText` sync).
/// `Main.blockKey` (`:20100`) has no port route.
pub(crate) fn input_text_sign_cancel(app: &mut App, live_text: &str) {
    app.sign_cancel_cache = live_text.to_string(); // `:20101`
    app.front = None; // `:20099` + `Close(quiet: true)`
    app.sign_inline = None; // `Main.editSign = false` (`:20099`)
    if let Some(p) = app.player.as_ref() {
        if p.sign >= 0 {
            app.npc_chat_text = store::get(&app.world.signs, p.sign as usize)
                .map(|s| s.text.clone())
                .unwrap_or_default(); // `:20102-20105`
        }
    }
}

/// `UIVirtualKeyboard.RestoreCanceledInput(1)` (`UIVirtualKeyboard.cs:
/// 1143-1151`): the cached text returns to `npcChatText` AND the keyboard
/// box, and the cache empties (the bottom row rebuilds without the restore
/// key, `:481-484`).
pub(crate) fn restore_canceled_sign_input(app: &mut App) {
    let cached = std::mem::take(&mut app.sign_cancel_cache);
    app.npc_chat_text = cached.clone(); // `:1147`
    if let Some(crate::app::flow::FrontScreen::Keyboard(s)) = app.front.as_mut() {
        s.state.text = cached
            .chars()
            .take(s.state.max_length)
            .collect(); // `:1148` — `this.Text = ...` -> `SetText`'s trim
    }
}

/// `Main.MouseOversClear`'s sign half (`Main.cs:47750-47751`, called at
/// `:17310`, ahead of the focus/menu returns): `signHover = -1`,
/// `signBubble = false` every accepted update — the scan below re-latches
/// them. The `cursorItemIcon*` clears (`:47746-47749`) live in
/// `App::frame()` (`signs.rs` no longer owns them).
pub(crate) fn mouse_overs_clear(app: &mut App) {
    app.sign_hover = -1;
    app.sign_bubble = false;
}

/// `IsInTileInteractionRange(targetX, targetY, TileReachCheckSettings.Simple)`
/// (`Player.cs:32320-32324`): `Simple.GetTileRegion` (`TileReachCheckSettings
/// .cs:53-62`) then `Collision.InTileBounds` — the same tile box `sign_tick`
/// and `chest::tile_in_simple_reach` use.
fn in_simple_tile_reach(p: &crate::player::Player, tx: i32, ty: i32) -> bool {
    let (reach_x, reach_y) = p.tile_interaction_reach();
    let lx = (p.x / 16.0) as i32 - reach_x;
    let ly = (p.y / 16.0) as i32 - reach_y;
    let hx = ((p.x + p.width) / 16.0).ceil() as i32 - 1 + reach_x;
    let hy = ((p.y + p.height) / 16.0).ceil() as i32 - 1 + reach_y;
    (lx..=hx).contains(&tx) && (ly..=hy).contains(&ty)
}

/// The sign half of `Player.TileInteractionsCheckLongDistance`
/// (`Player.cs:32339-32412`, reached from `LookForTileInteractions`
/// `:32257-32265` — the long-distance arm runs even OUT of reach): its head
/// rejects `!WorldGen.InWorld(myX, myY, 10)`, a null tile and `!active()`
/// (`:32341`), then a hovered sign tile latches `noThrow = 2` (`:32395`),
/// the bubble anchor `signX/signY` at the frame-decoded origin
/// (`:32396-32403` — `frameX/18 % 2`, `frameY/18`, the 2x2 sign's
/// top-left), and `Sign.ReadSign(CreateIfMissing: false)` (`:32404`) answers
/// the record index. The `signHover` latch (`:32405-32407`) additionally
/// needs the cursor INSIDE the origin's 2x2 box (`tileTargetX/Y` within
/// `[num5, num5+1] x [num6, num6+1]`).
///
/// The C# `cursorItemIconEnabled = false` / `cursorItemIconID = -1`
/// (`:32408-32409`) have no port state (the cursor-icon system is
/// unported — the tooltip's `!mouseText` gate covers the visible effect).
/// The smart-interact target override (`:32225-32229`) is unported: the
/// port's cursor cell IS `tileTargetX/Y`.
pub(crate) fn sign_hover_scan(app: &mut App, world_pos: glam::Vec2) {
    let Some(p) = app.player.as_ref() else {
        return;
    };
    if p.dead || p.ghost {
        return; // `UpdateDead`/`Ghost` return before `LookForTileInteractions`
    }
    if app.map.as_ref().is_some_and(|m| m.open) {
        return; // `Main.mapFullscreen` (`:32219`)
    }
    if app.bestiary_open {
        return; // `Main.InGameUI.CurrentState == Main.BestiaryUI` (`:32219`)
    }
    let x = (world_pos.x / tr_core::TILE_PX).floor() as i32;
    let y = (world_pos.y / tr_core::TILE_PX).floor() as i32;
    // `TileInteractionsCheckLongDistance` (`Player.cs:32341`):
    // `!WorldGen.InWorld(myX, myY, 10)` — `x < fluff || x >= maxTilesX -
    // fluff || y < fluff || y >= maxTilesY - fluff` (`WorldGen.cs` InWorld).
    if x < 10 || y < 10 || x >= app.world.width - 10 || y >= app.world.height - 10 {
        return;
    }
    let Some(t) = app.world.tile(x, y) else {
        return; // `Main.tile[myX, myY] == null` (`:32341`)
    };
    // `:32341` — `!Main.tile[myX, myY].active()` returns; `:32393` —
    // `Main.tileSign[type]`.
    if !t.active() || !is_sign_tile(t.kind) {
        return;
    }
    app.no_throw = 2; // `:32395`
    let (fx, fy) = (t.frame_x / 18, t.frame_y / 18);
    let ox = x - (fx % 2) as i32;
    let oy = y - fy as i32;
    app.sign_bubble = true; // `:32401`
    app.sign_x = ox * 16 + 16; // `:32402`
    app.sign_y = oy * 16; // `:32403`
    let idx = read_sign(&mut app.world, x, y, false); // `:32404`
    if idx != -1 && x >= ox && y >= oy && x <= ox + 1 && y <= oy + 1 {
        app.sign_hover = idx; // `:32407`
    }
}

/// The per-tick sign close (`Player.cs:27697-27712`): a missing record or a
/// sign whose 32x32 px box leaves the `TileReachCheckSettings.Simple` world
/// region closes with sound 11 (`CloseSign()` — not quiet). The
/// `Main.editSign` gate (`Player.cs:27713-27723`): the editor dies when the
/// index clears. Runs beside `chest::tick_open` in the player tick.
pub(crate) fn sign_tick(app: &mut App) {
    let Some(p) = app.player.as_ref() else {
        return;
    };
    if p.sign >= 0 {
        let record = store::get(&app.world.signs, p.sign as usize).map(|s| (s.x, s.y));
        let in_range = record.is_some_and(|(sx, sy)| {
            // `TileReachCheckSettings.Simple.GetWorldRegion`
            // (`TileReachCheckSettings.cs:53-62/:70-79`): the tile region
            // under the live reach statics, scaled to px with the +15 tail.
            let (rx, ry) = p.tile_interaction_reach();
            let lx = ((p.x / 16.0) as i32 - rx) * 16;
            let ly = ((p.y / 16.0) as i32 - ry) * 16;
            let hx = (((p.x + p.width) / 16.0).ceil() as i32 - 1 + rx) * 16 + 15;
            let hy = (((p.y + p.height) / 16.0).ceil() as i32 - 1 + ry) * 16 + 15;
            // `Rectangle.Intersects` over `(sign.x*16, sign.y*16, 32, 32)`.
            let (bx, by) = (sx * 16, sy * 16);
            bx < hx && bx + 32 > lx && by < hy && by + 32 > ly
        });
        if !in_range {
            close_sign(app, false); // `:27705`/:27710
        }
    }
    // `Player.cs:27713-27723` — `editSign && sign == -1` clears the editor.
    if app.sign_editing() && app.player.as_ref().is_some_and(|p| p.sign == -1) {
        app.front = None;
        app.sign_inline = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::app::flow::{FrontScreen, KeyboardTail};
    use crate::player::Player;
    use tr_core::tile::{Tile, FLAG_ACTIVE};

    fn sign_world() -> World {
        let mut w = World::new("t".into(), 64, 64);
        let mut t = Tile::default();
        t.kind = 55;
        t.flags |= FLAG_ACTIVE;
        t.frame_x = 18; // the right half of a 2-wide sign
        // A 2-wide sign: both halves are active sign tiles (`Sign.cs:26-35`
        // resolves the origin from the frame, then checks it).
        for x in [19, 20] {
            if let Some(cell) = w.tile_mut(x, 30) {
                *cell = t;
                cell.frame_x = if x == 19 { 0 } else { 18 };
            }
        }
        w
    }

    /// A headless App over the sign world with a spawned player standing
    /// next to the sign (the `interact_app` shape, chest.rs).
    fn sign_app() -> App {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = sign_world();
        app.player = Some(Player::spawn(&app.world));
        if let Some(p) = app.player.as_mut() {
            // Stand within the sign's reach (the spawn is far away in the
            // 8x8 flow world replaced above).
            p.x = 19.0 * 16.0;
            p.y = 28.0 * 16.0;
        }
        app
    }

    fn click(x: i32, y: i32) -> glam::Vec2 {
        glam::Vec2::new(x as f32 * 16.0 + 8.0, y as f32 * 16.0 + 8.0)
    }

    #[test]
    fn the_sign_origin_follows_the_frame() {
        let w = sign_world();
        assert_eq!(origin(&w, 20, 30), Some((19, 30)));
        assert_eq!(origin(&w, 21, 30), None, "not a sign tile");
    }

    #[test]
    fn the_sign_record_is_created_then_written() {
        let mut w = sign_world();
        let idx = find_or_create(&mut w.signs, 19, 30).unwrap();
        assert_eq!(store::get(&w.signs, idx).unwrap().text, "");
        text_sign(&mut w, idx, 19, 30, "hi".into());
        assert_eq!(store::get(&w.signs, idx).unwrap().text, "hi");
        // A dead tile kills the record (`Sign.cs:65-68`) — both halves, since
        // the origin (19, 30) is what `TextSign` checks.
        for x in [19, 20] {
            if let Some(cell) = w.tile_mut(x, 30) {
                *cell = Tile::default();
            }
        }
        text_sign(&mut w, idx, 19, 30, "gone".into());
        assert!(w.signs.is_empty());
    }

    // ---- W4-e10 gap census: the open/close menu-tails (WRITTEN NOT RUN) ----

    /// An App with a live player and one sign record at (19, 30).
    fn sign_app_with_record() -> App {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world = sign_world();
        app.player = Some(crate::player::Player::spawn(&app.world));
        let idx = find_or_create(&mut app.world.signs, 19, 30).unwrap();
        store::get_mut(&mut app.world.signs, idx).unwrap().text = "hello".into();
        app
    }

    /// W4-e10 — `Player.OpenSign` (`Player.cs:33862-33871`): ONE Menu_Open
    /// cue (`:33867`), the latch, the record's text into `npcChatText`;
    /// the CloseAll(quiet) prologue clears the chest/talk/inventory with
    /// NO extra cue. A negative index closes windows only — no cue, no
    /// latch.
    #[test]
    fn w4_e10_open_sign_latches_and_plays_one_menu_open() {
        let mut app = sign_app_with_record();
        // The prologue's victims: an open chest + talk latch + inventory.
        app.player.as_mut().unwrap().chest = 3;
        app.talk_npc = Some(0);
        app.inventory_open = true;
        let before = app.audio.played_count();
        open_sign(&mut app, 0);
        assert_eq!(app.audio.played_count(), before + 1, "`:33867` once");
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.sign, 0, "`:33868`");
        assert_eq!(p.chest, -1, "CloseAll's chest arm (quiet)");
        assert_eq!(app.talk_npc, None, "CloseAll's talk arm (quiet)");
        assert!(!app.inventory_open, "CloseAll's inventory arm (quiet)");
        assert_eq!(app.npc_chat_text, "hello", "`:33869`");
        // The negative index: windows close, no cue, no latch — and
        // `CloseAll(quiet: true)`'s `LocalPlayer.CloseSign(quiet)`
        // (`IngameUIWindows.cs:43`) still clears the previously open sign.
        app.player.as_mut().unwrap().chest = 2;
        let mid = app.audio.played_count();
        open_sign(&mut app, -1);
        assert_eq!(app.audio.played_count(), mid, "no cue for s < 0");
        assert_eq!(app.player.as_ref().unwrap().chest, -1);
        assert_eq!(app.player.as_ref().unwrap().sign, -1, "CloseSign(quiet)");
        assert!(app.npc_chat_text.is_empty(), "CloseSign cleared the text");
    }

    /// c2301 — `IngameUIWindows.CloseAll(quiet)` (`IngameUIWindows.cs:43`)
    /// calls `Main.LocalPlayer.CloseSign(quiet)`: the open sign closes
    /// (index, editor latch, `npcChatText`) with NO sound 11 under quiet.
    #[test]
    fn close_all_windows_quiet_closes_the_sign_without_a_cue() {
        let mut app = sign_app_with_record();
        open_sign(&mut app, 0);
        open_sign_keyboard(&mut app);
        assert!(app.sign_editing());
        let before = app.audio.played_count();
        close_all_windows_quiet(&mut app);
        assert_eq!(app.player.as_ref().unwrap().sign, -1, "`:43` CloseSign(quiet)");
        assert!(app.npc_chat_text.is_empty(), "`:33854` npcChatText cleared");
        assert!(!app.sign_editing(), "`:33853` Main.editSign = false");
        assert_eq!(app.audio.played_count(), before, "quiet: no sound 11");
    }

    /// A5-C0489 — `IngameUIWindows.CloseAll` (`IngameUIWindows.cs:24-27`,
    /// `:32`): the quiet helper closes the in-game options window
    /// (`IngameOptions.Close(quiet)`, gated on `Main.setKey == -1`) and
    /// deactivates capture (`CaptureManager.Instance.Active = false`), the
    /// two arms it omitted while `open_sign` compensated piecemeal and its
    /// twin `close_all_ingame_windows` had both.
    #[test]
    fn a5_c0489_close_all_windows_quiet_closes_options_and_capture() {
        let mut app = sign_app_with_record();
        app.ingame_options.open();
        assert!(app.ingame_options.open);
        assert_eq!(app.capture.set_active(true).as_deref(), Some("Menu_Open"));
        assert!(app.capture.interface.active);
        let before = app.audio.played_count();
        close_all_windows_quiet(&mut app);
        assert!(!app.ingame_options.open, "`:24-27` IngameOptions.Close(quiet)");
        assert!(!app.capture.interface.active, "`:32` CaptureManager.Active = false");
        // `ToggleCamera(false)`'s own active-edge sound 11 is not gated by
        // `quiet` in C# (`CaptureInterface.ToggleCamera`), same as clicks.rs.
        assert_eq!(app.audio.played_count(), before + 1);
        // Second call: capture is already off and options already closed.
        let mid = app.audio.played_count();
        close_all_windows_quiet(&mut app);
        assert_eq!(app.audio.played_count(), mid, "no active edge, no cue");

        // `Main.setKey != -1` (a listening key-rebind row): IngameOptions.Close
        // refuses to close the window (`IngameOptions.cs:99-101`).
        app.ingame_options.open();
        app.ingame_options.controls.listening =
            Some(("sp1", crate::input_profiles::InputMode::Keyboard));
        close_all_windows_quiet(&mut app);
        assert!(app.ingame_options.open, "Close blocked while rebinding");
        app.ingame_options.controls.listening = None;
        close_all_windows_quiet(&mut app);
        assert!(!app.ingame_options.open);
    }

    /// W4-e10 — `Player.CloseSign` (`Player.cs:33848-33860`): a live latch
    /// clears + empties the text + ONE Menu_Close (`:33857`); `quiet`
    /// suppresses the cue only; a closed latch is a draw/cue-free no-op.
    #[test]
    fn w4_e10_close_sign_plays_one_menu_close_unless_quiet() {
        let mut app = sign_app_with_record();
        open_sign(&mut app, 0);
        let before = app.audio.played_count();
        close_sign(&mut app, false);
        assert_eq!(app.audio.played_count(), before + 1, "`:33857`");
        assert_eq!(app.player.as_ref().unwrap().sign, -1, "`:33852`");
        assert!(app.npc_chat_text.is_empty(), "`:33854`");
        // The closed latch: no cue.
        let mid = app.audio.played_count();
        close_sign(&mut app, false);
        assert_eq!(app.audio.played_count(), mid, "`:33850` no-op");
        // Quiet: state clears, no cue.
        open_sign(&mut app, 0);
        let mid = app.audio.played_count();
        close_sign(&mut app, true);
        assert_eq!(app.audio.played_count(), mid, "quiet suppresses");
        assert_eq!(app.player.as_ref().unwrap().sign, -1);
    }

    /// W4-e10 — the per-tick range close (`Player.cs:27697-27712`): the
    /// record in reach keeps the sign; a record gone (the try/catch arm)
    /// or out of the Simple region closes WITH the cue.
    #[test]
    fn w4_e10_the_sign_range_close_fires_on_gone_or_far_records() {
        let mut app = sign_app_with_record();
        // Stand the player beside the sign (19*16, 30*16).
        {
            let p = app.player.as_mut().unwrap();
            p.x = 19.0 * 16.0;
            p.y = 30.0 * 16.0;
        }
        open_sign(&mut app, 0);
        let before = app.audio.played_count();
        sign_tick(&mut app);
        assert_eq!(app.player.as_ref().unwrap().sign, 0, "in reach: stays");
        assert_eq!(app.audio.played_count(), before, "no cue in reach");
        // Far record: the region no longer intersects — close + cue.
        app.world.signs[0].as_mut().unwrap().x = 500;
        sign_tick(&mut app);
        assert_eq!(app.player.as_ref().unwrap().sign, -1, "`:27705`");
        assert_eq!(app.audio.played_count(), before + 1, "the close cue");
        // Gone record (the null arm): re-open, null the slot, close + cue.
        app.world.signs[0].as_mut().unwrap().x = 19;
        open_sign(&mut app, 0);
        app.world.signs[0] = None;
        let mid = app.audio.played_count();
        sign_tick(&mut app);
        assert_eq!(app.player.as_ref().unwrap().sign, -1, "`:27710`");
        assert_eq!(app.audio.played_count(), mid + 1);
    }

    /// c21274 — the range-close box reads the LIVE `player.width` /
    /// `player.height` (`TileReachCheckSettings.cs:58-61`), not the const
    /// `WIDTH`/`HEIGHT`: a narrow (mounted-transform) hitbox shrinks the
    /// upper tile edge, so a sign the 20-px box reached falls out of range.
    #[test]
    fn sign_tick_range_uses_the_live_player_width() {
        let mut app = sign_app_with_record();
        let rx = app.player.as_ref().unwrap().tile_interaction_reach().0;
        // Sign record at the 20-px box's upper tile edge (21 + rx).
        app.world.signs[0].as_mut().unwrap().x = 21 + rx;
        {
            let p = app.player.as_mut().unwrap();
            // Standing at px 318: (318 + 20)/16 ceil = 22 -> HX = 21 + rx;
            // (318 + 14)/16 ceil = 21 -> HX = 20 + rx.
            p.x = 19.0 * 16.0 + 14.0;
            p.y = 30.0 * 16.0;
            p.sign = 0;
        }
        sign_tick(&mut app);
        assert_eq!(
            app.player.as_ref().unwrap().sign, 0,
            "width 20: the sign box starts at (21+rx)*16, inside HX*16 + 15"
        );
        {
            let p = app.player.as_mut().unwrap();
            p.width = 14.0;
        }
        sign_tick(&mut app);
        assert_eq!(
            app.player.as_ref().unwrap().sign, -1,
            "width 14: HX = (20+rx)*16 + 15 < (21+rx)*16 -> sign closes"
        );
    }

    /// W4-f22 — `Sign.ReadSign` (`Sign.cs:24-61`): the create-if-missing
    /// arm claims the slot, the non-create arm answers -1 on a miss, and a
    /// non-sign tile kills the record and answers -1.
    #[test]
    fn read_sign_creates_only_when_asked() {
        let mut w = sign_world();
        assert_eq!(read_sign(&mut w, 20, 30, false), -1, "no record yet");
        assert!(w.signs.is_empty());
        assert_eq!(read_sign(&mut w, 20, 30, true), 0, "the first free slot");
        assert_eq!(read_sign(&mut w, 19, 30, false), 0, "the left half resolves");
        // A non-sign tile kills the record (`:31-35`).
        if let Some(cell) = w.tile_mut(19, 30) {
            *cell = Tile::default();
        }
        assert_eq!(read_sign(&mut w, 20, 30, true), -1);
        assert!(w.signs.is_empty(), "KillSign ran");
    }

    /// W4-f22 — the right-click arm (`Player.cs:33003-33034`): the first
    /// click opens (sound 10, the index latch, the text read), the re-click
    /// on the SAME sign closes (sound 11, the text clear).
    #[test]
    fn the_right_click_opens_then_closes_the_sign() {
        let mut app = sign_app();
        assert!(try_open_sign_at_cursor(&mut app, click(20, 30)));
        assert_eq!(app.player.as_ref().unwrap().sign, 0, "OpenSign latched");
        assert_eq!(app.npc_chat_text, "", "the fresh record reads empty");
        // Write a text, close, re-open: the read display returns it.
        text_sign(&mut app.world, 0, 19, 30, "hello".into());
        assert!(try_open_sign_at_cursor(&mut app, click(19, 30)));
        assert_eq!(app.player.as_ref().unwrap().sign, -1, "the re-click closed");
        assert!(app.npc_chat_text.is_empty(), "CloseSign cleared the text");
        assert!(try_open_sign_at_cursor(&mut app, click(20, 30)));
        assert_eq!(app.npc_chat_text, "hello", "OpenSign re-read the record");
        // A non-sign tile does not consume the click.
        assert!(!try_open_sign_at_cursor(&mut app, click(5, 5)));
    }

    /// c2304 — the sign arm sits in `TileInteractionsUse`, reached only
    /// through `LookForTileInteractions`' `IsInTileInteractionRange(Simple)`
    /// (`Player.cs:32257-32261`) and `TileInteractionsCheck`'s `.active()`
    /// gate (`:32332-32336`): an inactive tile or an out-of-reach click does
    /// not consume the right click.
    #[test]
    fn the_right_click_needs_an_active_sign_tile_in_reach() {
        let mut app = sign_app();
        for x in [19, 20] {
            if let Some(c) = app.world.tile_mut(x, 30) {
                c.flags &= !FLAG_ACTIVE;
            }
        }
        assert!(
            !try_open_sign_at_cursor(&mut app, click(20, 30)),
            "inactive sign tile: TileInteractionsCheck never calls Use"
        );
        assert_eq!(app.player.as_ref().unwrap().sign, -1);
        for x in [19, 20] {
            if let Some(c) = app.world.tile_mut(x, 30) {
                c.flags |= FLAG_ACTIVE;
            }
        }
        // Active again, but the player walks far away (outside Simple reach).
        if let Some(p) = app.player.as_mut() {
            p.x = 60.0 * 16.0;
            p.y = 60.0 * 16.0;
        }
        assert!(
            !try_open_sign_at_cursor(&mut app, click(20, 30)),
            "out-of-reach sign tile: LookForTileInteractions skips Use"
        );
        assert_eq!(app.player.as_ref().unwrap().sign, -1);
        // Back in reach: opens.
        if let Some(p) = app.player.as_mut() {
            p.x = 19.0 * 16.0;
            p.y = 28.0 * 16.0;
        }
        assert!(try_open_sign_at_cursor(&mut app, click(20, 30)));
        assert_eq!(app.player.as_ref().unwrap().sign, 0);
    }

    /// W4-f22 — `IngameFancyUI.OpenVirtualKeyboard(1)` (`IngameFancyUI.cs:
    /// 136-145`): the ctx-1 request shape — `UI.EnterMessage`, the sign
    /// text prefill, `allowEmpty: false`, **maxLength 1200** (the census
    /// pin — NOT 500), the SignEdit tail, no back screen.
    #[test]
    fn the_sign_keyboard_opens_with_the_1200_cap() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = sign_app();
        assert!(try_open_sign_at_cursor(&mut app, click(20, 30)));
        text_sign(&mut app.world, 0, 19, 30, "stored".into());
        app.npc_chat_text = "stored".into();
        open_sign_keyboard(&mut app);
        let Some(FrontScreen::Keyboard(s)) = app.front.as_ref() else {
            panic!("the sign keyboard is live");
        };
        assert_eq!(s.request.label, crate::ui::keyboard::enter_message());
        assert_eq!(s.request.initial, "stored", "the npcChatText prefill");
        assert_eq!(s.state.text, "stored");
        assert!(!s.request.allow_empty, "`:145` — allowEmpty: false");
        assert_eq!(s.request.max_length, 1200, "`:145` — the literal 1200");
        assert_eq!(s.request.context, crate::ui::keyboard::Context::Sign);
        assert_eq!(s.tail, KeyboardTail::SignEdit);
        assert!(s.back.is_none(), "the sign tail returns to gameplay");
        assert!(app.sign_editing(), "Main.editSign == the session");
        assert!(app.menu.is_none(), "the single-mode invariant holds");
    }

    /// W4-f22 — `Main.SubmitSignText` (`Main.cs:41774-41784`): the live
    /// text lands on the record, the editor closes, the sign stays open
    /// (the dialog keeps reading). The 1200 cap trims through the
    /// keyboard's `write_str` (`SetTextMaxLength`, `:428`).
    #[test]
    fn the_submit_writes_the_record_and_closes_the_editor() {
        let mut app = sign_app();
        assert!(try_open_sign_at_cursor(&mut app, click(20, 30)));
        open_sign_keyboard(&mut app);
        if let Some(FrontScreen::Keyboard(s)) = app.front.as_mut() {
            crate::ui::keyboard::write_str(&mut s.state, "line one\nline two");
        }
        // The 1200 cap: a 1300-char write trims to 1200.
        if let Some(FrontScreen::Keyboard(s)) = app.front.as_mut() {
            s.state.text.clear();
            crate::ui::keyboard::write_str(&mut s.state, &"x".repeat(1300));
            assert_eq!(s.state.text.chars().count(), 1200, "the ctor cap");
            s.state.text = "line one\nline two".into();
        }
        app.keyboard_submit();
        assert!(!app.sign_editing(), "editSign = false (`:41779`)");
        assert_eq!(store::get(&app.world.signs, 0).unwrap().text, "line one\nline two");
        assert_eq!(app.player.as_ref().unwrap().sign, 0, "the sign stays open");
    }

    /// W4-f22 — `Main.InputTextSignCancel` (`Main.cs:20097-20106`): the
    /// cancel parks the LIVE text in `_cancelCacheSign`, the record keeps
    /// its stored text, `npcChatText` re-reads it, and the restore key
    /// (`RestoreCanceledInput`, `UIVirtualKeyboard.cs:1143-1151`) returns
    /// the cache to the box and empties it.
    #[test]
    fn the_cancel_caches_and_the_restore_spends_it() {
        let mut app = sign_app();
        assert!(try_open_sign_at_cursor(&mut app, click(20, 30)));
        text_sign(&mut app.world, 0, 19, 30, "stored".into());
        app.npc_chat_text = "stored".into();
        open_sign_keyboard(&mut app);
        if let Some(FrontScreen::Keyboard(s)) = app.front.as_mut() {
            s.state.text = "draft".into();
        }
        app.keyboard_cancel();
        assert!(!app.sign_editing(), "the editor closed");
        assert_eq!(app.sign_cancel_cache, "draft", "CacheCanceledInput(1)");
        assert_eq!(store::get(&app.world.signs, 0).unwrap().text, "stored", "the cancel never wrote");
        assert_eq!(app.npc_chat_text, "stored", "`:20104` — the re-read");
        // Re-open: the cache is non-empty, so CanRestore holds.
        open_sign_keyboard(&mut app);
        assert!(!app.sign_cancel_cache.is_empty());
        restore_canceled_sign_input(&mut app);
        assert!(app.sign_cancel_cache.is_empty(), "the cache emptied");
        assert_eq!(app.npc_chat_text, "draft", "`:1147`");
        let Some(FrontScreen::Keyboard(s)) = app.front.as_ref() else {
            panic!("the keyboard stayed live");
        };
        assert_eq!(s.state.text, "draft", "`:1148` — this.Text = ...");
    }

    /// W4-f22 — the per-tick range close (`Player.cs:27697-27712`): a
    /// player walking out of the sign's 32x32-box reach closes with the
    /// dialog clear; the `Main.editSign` gate (`Player.cs:27713-27723`)
    /// kills the editor when the index clears.
    #[test]
    fn walking_out_of_range_closes_the_sign_and_the_editor() {
        let mut app = sign_app();
        assert!(try_open_sign_at_cursor(&mut app, click(20, 30)));
        open_sign_keyboard(&mut app);
        assert!(app.sign_editing());
        // Teleport far away — outside the Simple region.
        if let Some(p) = app.player.as_mut() {
            p.x = 60.0 * 16.0;
            p.y = 60.0 * 16.0;
        }
        sign_tick(&mut app);
        assert_eq!(app.player.as_ref().unwrap().sign, -1, "CloseSign ran");
        assert!(!app.sign_editing(), "the editSign gate cleared the editor");
        assert!(app.npc_chat_text.is_empty());
    }

    /// W4-f22 — `Player.KillMe`'s dead tick (`Player.cs:17115`): the sign
    /// index clears; the next `sign_tick` kills the editor.
    #[test]
    fn the_dead_tick_drops_the_sign() {
        let mut app = sign_app();
        assert!(try_open_sign_at_cursor(&mut app, click(20, 30)));
        open_sign_keyboard(&mut app);
        if let Some(p) = app.player.as_mut() {
            p.update_dead(false, false, false, false, false);
        }
        assert_eq!(app.player.as_ref().unwrap().sign, -1, "`:17115`");
        sign_tick(&mut app);
        assert!(!app.sign_editing(), "the editSign gate (`Player.cs:27715-27717`)");
    }

    /// W4-f22 — the sign hover/bubble latch (`Player.cs:32393-32411`): a
    /// hovered sign tile sets `noThrow = 2`, the bubble anchor at the
    /// frame-decoded origin (`signX = ox*16+16`, `signY = oy*16`), and
    /// `signHover` to the record index when the cursor is inside the
    /// origin's 2x2 box. `MouseOversClear` (`Main.cs:47750-47751`) clears
    /// both latches each update.
    #[test]
    fn the_hover_scan_latches_the_bubble_and_the_hover() {
        let mut app = sign_app();
        // A record at the origin so ReadSign(CreateIfMissing:false) finds it.
        let idx = find_or_create(&mut app.world.signs, 19, 30).unwrap();
        text_sign(&mut app.world, idx, 19, 30, "hello".into());
        mouse_overs_clear(&mut app);
        assert_eq!(app.sign_hover, -1);
        assert!(!app.sign_bubble);
        // Hover the RIGHT half (20, 30): origin (19, 30), cursor inside the
        // 2x2 box -> signHover latches.
        sign_hover_scan(&mut app, click(20, 30));
        assert_eq!(app.no_throw, 2, "`:32395`");
        assert!(app.sign_bubble, "`:32401`");
        assert_eq!(app.sign_x, 19 * 16 + 16, "`:32402`");
        assert_eq!(app.sign_y, 30 * 16, "`:32403`");
        assert_eq!(app.sign_hover, idx as i32, "`:32407`");
        // The clear re-derives.
        mouse_overs_clear(&mut app);
        assert_eq!(app.sign_hover, -1);
        assert!(!app.sign_bubble);
    }

    /// W4-f22 — the hover latch needs a LIVE record: with no record,
    /// `ReadSign(CreateIfMissing:false)` answers -1, so the bubble still
    /// latches (the tile is hovered) but `signHover` stays -1
    /// (`Player.cs:32405-32407`).
    #[test]
    fn the_hover_without_a_record_latches_only_the_bubble() {
        let mut app = sign_app();
        sign_hover_scan(&mut app, click(20, 30));
        assert!(app.sign_bubble, "the tile is hovered");
        assert_eq!(app.sign_hover, -1, "no record -> ReadSign -1");
        assert!(app.world.signs.is_empty(), "CreateIfMissing:false never creates");
    }

    /// W4-f22 — a non-sign tile never latches (`Player.cs:32393`'s
    /// `Main.tileSign` gate).
    #[test]
    fn the_hover_scan_ignores_non_sign_tiles() {
        let mut app = sign_app();
        sign_hover_scan(&mut app, click(5, 5));
        assert!(!app.sign_bubble);
        assert_eq!(app.sign_hover, -1);
        assert_eq!(app.no_throw, 0);
    }

    /// c2305 — `TileInteractionsCheckLongDistance` opens with
    /// `if (!WorldGen.InWorld(myX, myY, 10) || Main.tile[myX, myY] == null ||
    /// !Main.tile[myX, myY].active()) return;` (`Player.cs:32341`): an
    /// inactive sign tile and a tile within 10 of the world edge never latch
    /// the bubble/hover.
    #[test]
    fn the_hover_scan_needs_an_active_tile_and_in_world_fluff_10() {
        // Inactive sign tile at the usual spot.
        let mut app = sign_app();
        let idx = find_or_create(&mut app.world.signs, 19, 30).unwrap();
        text_sign(&mut app.world, idx, 19, 30, "hello".into());
        for x in [19, 20] {
            if let Some(c) = app.world.tile_mut(x, 30) {
                c.flags &= !FLAG_ACTIVE;
            }
        }
        sign_hover_scan(&mut app, click(20, 30));
        assert!(!app.sign_bubble, "`:32341` inactive tile returns");
        assert_eq!(app.sign_hover, -1);
        assert_eq!(app.no_throw, 0);
        // An active sign tile near the world edge (x = 5 < fluff 10).
        let mut app = sign_app();
        for x in [5, 6] {
            if let Some(c) = app.world.tile_mut(x, 5) {
                c.kind = 55;
                c.flags |= FLAG_ACTIVE;
                c.frame_x = if x == 5 { 0 } else { 18 };
            }
        }
        sign_hover_scan(&mut app, click(5, 5));
        assert!(!app.sign_bubble, "`:32341` InWorld(..., 10) fails at x=5");
        assert_eq!(app.sign_hover, -1);
        assert_eq!(app.no_throw, 0);
    }

    /// W4-f22 — the lazy kill-on-break (`WorldGen.cs:44124-44127`): breaking
    /// a sign tile kills its record at the frame-decoded origin; the open
    /// C# `Sign.KillSign` nulls the slot IN PLACE: the open slot reads `None`
    /// on the next `sign_tick`, which closes the dialog + editor with sound
    /// 11 (the null-in-place + next-tick close).
    #[test]
    fn breaking_the_open_sign_kills_the_record_and_closes_the_editor() {
        let mut app = sign_app();
        assert!(try_open_sign_at_cursor(&mut app, click(20, 30)));
        text_sign(&mut app.world, 0, 19, 30, "stored".into());
        app.npc_chat_text = "stored".into();
        open_sign_keyboard(&mut app);
        assert!(app.sign_editing());
        assert_eq!(app.world.signs.len(), 1);
        // Break the RIGHT half (20, 30): frame_x 18 -> origin (19, 30).
        kill_broken_sign_record(&mut app, 55, 20, 30, 18, 0);
        assert!(app.world.signs.is_empty(), "Sign.KillSign at the origin");
        // C# nulls slot 0 in place: `Player.sign` keeps its stable slot and
        // the now-null slot makes the next `sign_tick` close (Sign.cs:13-22).
        let open = app.player.as_ref().unwrap().sign;
        assert_eq!(open, 0, "the stable slot, not a remap");
        assert!(store::get(&app.world.signs, open as usize).is_none(), "slot 0 is null");
        sign_tick(&mut app);
        assert_eq!(app.player.as_ref().unwrap().sign, -1, "CloseSign ran");
        assert!(!app.sign_editing(), "the editSign gate cleared the editor");
        assert!(app.npc_chat_text.is_empty());
    }

    /// W4-f22 / c21259 — breaking a DIFFERENT sign leaves the open record its
    /// slot: C# `Sign.KillSign` (`Sign.cs:13-22`) nulls the dead slot IN PLACE
    /// and never rewrites `Player.sign`; the open record keeps slot 1, slot 0
    /// becomes null (`Sign.ReadSign` `Sign.cs:37-44` preserves slot identity).
    #[test]
    fn breaking_another_sign_keeps_the_open_record_identity() {
        let mut app = sign_app();
        // Give (5,5) a live 2-wide sign tile, else `text_sign` kills the
        // record it just created (Sign.cs:63-73's dead-tile arm).
        for x in [5, 6] {
            if let Some(cell) = app.world.tile_mut(x, 5) {
                *cell = tr_core::tile::Tile { kind: 55, ..Default::default() };
                cell.flags |= tr_core::tile::FLAG_ACTIVE;
                cell.frame_x = if x == 5 { 0 } else { 18 };
            }
        }
        // Two records: (5,5) first (the one to break), (19,30) opened.
        let b = find_or_create(&mut app.world.signs, 5, 5).unwrap();
        text_sign(&mut app.world, b, 5, 5, "drop".into());
        let a = find_or_create(&mut app.world.signs, 19, 30).unwrap();
        text_sign(&mut app.world, a, 19, 30, "keep".into());
        assert_eq!(a, 1, "the open record is second");
        if let Some(p) = app.player.as_mut() {
            p.sign = a as i32; // open the SECOND record (index 1)
        }
        app.npc_chat_text = "keep".into();
        // Break the sign at (5,5) (frame 0 -> origin (5,5)).
        kill_broken_sign_record(&mut app, 55, 5, 5, 0, 0);
        assert!(
            store::get(&app.world.signs, 0).is_none(),
            "the killed (5,5) slot 0 is null in place"
        );
        assert!(
            app.world.signs.len() == 2,
            "the slot array keeps slot 1 occupied (no splice)"
        );
        // `Player.sign` still holds slot 1 — the EXACT C# slot id.
        let open_idx = app.player.as_ref().unwrap().sign;
        assert_eq!(open_idx, 1, "Player.sign keeps its stable slot");
        let survivor = store::find_slot(&app.world.signs, 19, 30).expect("survived");
        assert_eq!(open_idx as usize, survivor, "Player.sign addresses the opened slot");
        assert_eq!(store::get(&app.world.signs, open_idx as usize).unwrap().text, "keep");
        assert_eq!(app.npc_chat_text, "keep", "the dialog keeps reading");
    }

    /// W4-f22 — the 395 item frame shares `CheckSign` but is NOT swept
    /// (`type != 395`, `WorldGen.cs:44124-44127`). The arrow signs 510/511
    /// DO reach `CheckSign` (`WorldGen.cs:87355-87362`) and run
    /// `Sign.KillSign` (c2302).
    #[test]
    fn the_item_frame_kind_is_not_swept() {
        let mut app = sign_app();
        let idx = find_or_create(&mut app.world.signs, 19, 30).unwrap();
        text_sign(&mut app.world, idx, 19, 30, "kept".into());
        kill_broken_sign_record(&mut app, 395, 20, 30, 18, 0);
        assert_eq!(app.world.signs.len(), 1, "395 is not a tileSign kind");
    }

    /// c2302 — `WorldGen.cs:87355-87362` routes 510/511 to `CheckSign`, and
    /// its destroy tail runs `if (type != 395) Sign.KillSign(num7, num8)`
    /// (`WorldGen.cs:44124-44127`) even though the arrow signs are not
    /// `tileSign` kinds (they carry no record of their own, but a broken
    /// arrow sign still sweeps the origin's record like the C#).
    #[test]
    fn the_arrow_sign_kinds_sweep_the_origin_record() {
        for kind in [510u16, 511] {
            let mut app = sign_app();
            let idx = find_or_create(&mut app.world.signs, 19, 30).unwrap();
            text_sign(&mut app.world, idx, 19, 30, "stale".into());
            // Break the right half (20, 30): frame_x 18 -> origin (19, 30).
            kill_broken_sign_record(&mut app, kind, 20, 30, 18, 0);
            assert!(app.world.signs.is_empty(), "Sign.KillSign ran for {kind}");
        }
        // A tile kind outside the `CheckSign` caller set never sweeps.
        let mut app = sign_app();
        let idx = find_or_create(&mut app.world.signs, 19, 30).unwrap();
        text_sign(&mut app.world, idx, 19, 30, "kept".into());
        kill_broken_sign_record(&mut app, 1, 20, 30, 18, 0);
        assert_eq!(app.world.signs.len(), 1, "kind 1 is not a CheckSign caller");
    }

    /// c2303 — a second break while `player.sign` is ALREADY a null slot
    /// must keep the missing-record index (`sign >= 0`), so the next tick
    /// still sees `Main.sign[this.sign] == null` and runs `CloseSign()`
    /// (`Player.cs:27697-27712`: sound 11, dialog clear, editor gate).
    #[test]
    fn a_second_break_keeps_the_null_slot_and_sign_tick_closes() {
        let mut app = sign_app();
        assert!(try_open_sign_at_cursor(&mut app, click(20, 30)));
        text_sign(&mut app.world, 0, 19, 30, "stored".into());
        app.npc_chat_text = "stored".into();
        open_sign_keyboard(&mut app);
        assert!(app.sign_editing());
        kill_broken_sign_record(&mut app, 55, 20, 30, 18, 0);
        assert!(app.player.as_ref().unwrap().sign >= 0, "null slot, not -1");
        // Second break before the tick: the record is already a null slot.
        kill_broken_sign_record(&mut app, 55, 20, 30, 18, 0);
        let open = app.player.as_ref().unwrap().sign;
        assert_eq!(open, 0, "still the stable slot");
        assert!(store::get(&app.world.signs, open as usize).is_none(), "still the null slot");
        let before = app.audio.played_count();
        sign_tick(&mut app);
        assert_eq!(app.player.as_ref().unwrap().sign, -1, "CloseSign ran");
        assert_eq!(app.audio.played_count(), before + 1, "sound 11");
        assert!(app.npc_chat_text.is_empty(), "npcChatText cleared");
        assert!(!app.sign_editing(), "the editSign gate cleared the editor");
    }

    /// W4-f22 — the tombstone epitaph DISPLAY (deviation 4; the d2 sweep
    /// owns the `misc_text` WRITE — `projectile_ai_tombstone.rs`'s
    /// `Sign.ReadSign`/`TextSign` at tile 85). Tile 85 IS a `tileSign` kind
    /// (`Main.cs:10368`), so the C# carries NO read-only difference for
    /// tombstones: the sign-read path shows the epitaph exactly like any
    /// sign text. This witness stands in for the d2 write (a record at a
    /// tile-85 origin holding the death text) and verifies the read/display
    /// half — `OpenSign`'s `npcChatText` read (`Player.cs:33869`) and the
    /// hover tooltip's text — surface the epitaph unchanged.
    #[test]
    fn the_tombstone_epitaph_reads_through_the_sign_path() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = flow_app(None, vec![], vec![]);
        let mut w = World::new("tomb".into(), 64, 64);
        // A 2x2 tombstone (tile 85) at origin (19, 30), the d2 placement
        // shape (`projectile_ai_tombstone.rs`'s TileObject.Place).
        for x in [19, 20] {
            for y in [30, 31] {
                if let Some(cell) = w.tile_mut(x, y) {
                    cell.kind = 85;
                    cell.flags |= FLAG_ACTIVE;
                    cell.frame_x = if x == 19 { 0 } else { 18 };
                    cell.frame_y = if y == 30 { 0 } else { 18 };
                }
            }
        }
        app.world = w;
        app.player = Some(Player::spawn(&app.world));
        if let Some(p) = app.player.as_mut() {
            p.x = 19.0 * 16.0;
            p.y = 28.0 * 16.0;
        }
        // The d2 write stand-in: the epitaph record at the tile-85 origin.
        let idx = find_or_create(&mut app.world.signs, 19, 30).unwrap();
        let epitaph = "Tester was slain...";
        text_sign(&mut app.world, idx, 19, 30, epitaph.into());
        // The read display: OpenSign latches npcChatText = the epitaph.
        assert!(try_open_sign_at_cursor(&mut app, click(20, 30)));
        assert_eq!(app.npc_chat_text, epitaph, "OpenSign reads the epitaph");
        // The hover tooltip's text is the same record (no read-only gate).
        sign_hover_scan(&mut app, click(20, 30));
        assert_eq!(app.sign_hover, idx as i32);
        assert_eq!(store::get(&app.world.signs, app.sign_hover as usize).unwrap().text, epitaph);
        // The editor opens on the epitaph (the C# has no tombstone lock).
        open_sign_keyboard(&mut app);
        let Some(FrontScreen::Keyboard(s)) = app.front.as_ref() else {
            panic!("the sign keyboard is live");
        };
        assert_eq!(s.request.initial, epitaph, "the prefill is the epitaph");
    }

    /// W4-f22 retire — the sign-item placement census: the sign item is
    /// **171** (`ItemID.cs:1886` — NOT 177, which is Sapphire `:1898`),
    /// `createTile 55` (`Item.cs:3140-3148`). The full place-item family:
    /// 171→55, 321 Tombstone→85 style 0 (`:4551-4558`), 1173-1177→85 styles
    /// 1-5 (`:12106-12150`), 3229-3233 Rich Gravestones (the GOLD variants)
    /// →85 styles 6-10 (`:25156-25168`, `placeStyle = 6 + type - 3229`),
    /// 3617 Announcement Box→425 (`:27592-27601`, `mech: true`), 4319/4320
    /// Arrow Signs→510/511 (`:31291-31310` — NOT `tileSign` kinds, they
    /// carry no record), 4710 Tattered Wood Sign→573 (`:32745-32753`).
    /// There is NO wood/stone/metal sign-item family — the one Sign item
    /// places the one tile 55; the "styles" are the tombstone variants and
    /// the mounting alternates (the place-route witnesses in
    /// `tr-core/edit/place.rs`).
    #[test]
    fn the_sign_item_rows_place_the_sign_tiles() {
        let cases: &[(u16, u16, i32)] = &[
            (171, 55, 0),
            (321, 85, 0),
            (1173, 85, 1),
            (1174, 85, 2),
            (1175, 85, 3),
            (1176, 85, 4),
            (1177, 85, 5),
            (3229, 85, 6),
            (3230, 85, 7),
            (3231, 85, 8),
            (3232, 85, 9),
            (3233, 85, 10),
            (3617, 425, 0),
            (4319, 510, 0),
            (4320, 511, 0),
            (4710, 573, 0),
        ];
        for &(item, tile, style) in cases {
            assert_eq!(
                crate::registry::place_tile(item),
                Some(tile),
                "item {item} places tile {tile}"
            );
            assert_eq!(
                crate::registry::place_style(item),
                style,
                "item {item} placeStyle {style}"
            );
        }
        // The `tileSign` set is exactly 55/85/425/573 (`Main.cs:10367-10370`)
        // — the arrow signs 510/511 place but never carry a sign record (their
        // break still sweeps the origin's record via `CheckSign`, c2302).
        for kind in [55u16, 85, 425, 573] {
            assert!(is_sign_tile(kind));
        }
        assert!(!is_sign_tile(510));
        assert!(!is_sign_tile(511));
        assert!(!is_sign_tile(395), "the item frame shares CheckSign, not tileSign");
        // The Announcement Box is a wiring device (`mech`, `Item.cs:27600`).
        assert!(crate::registry::get(3617).unwrap().mech);
    }

    /// A10-0068 — `UIVirtualKeyboard.CanDisplay(1)` (`UIVirtualKeyboard.cs:
    /// 1126-1133`, via `IngameFancyUI.CanShowVirtualKeyboard`, `:81-84`): the
    /// ctx-1 sign keyboard is shown only for `Main.screenHeight > 700`.
    #[test]
    fn a10_0068_can_show_sign_keyboard_gate_is_height_above_700() {
        assert!(!can_show_sign_keyboard_height(700.0), "700 is not > 700");
        assert!(!can_show_sign_keyboard_height(600.0));
        assert!(can_show_sign_keyboard_height(701.0));
        assert!(can_show_sign_keyboard_height(720.0));
    }

    /// A10-0068 — `IngameFancyUI.cs:129-132` + `Main.InputTextSign`
    /// (`Main.cs:20062-20079`): at `Main.screenHeight <= 700` (1280x720
    /// physical @ UIScale 1.2 -> 1066x600 logical) the ctx-1 keyboard state is
    /// NOT mounted: `Main.editSign` is the inline editor over `npcChatText`,
    /// typed chars + Enter ('\n') edit it, the dialog's Save click writes the
    /// record, and Escape runs `InputTextSignCancel` (cache + re-read).
    #[test]
    fn a10_0068_short_screen_uses_the_inline_input_text_sign_editor() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = sign_app();
        app.settings.ui_scale = 1.2;
        assert!(app.hud_screen_size().1 <= 700.0, "720 / 1.2 -> 600 logical");
        assert!(!can_show_sign_keyboard(&app));
        assert!(try_open_sign_at_cursor(&mut app, click(20, 30)));
        text_sign(&mut app.world, 0, 19, 30, "stored".into());
        app.npc_chat_text = "stored".into();
        let before = app.audio.played_count();
        open_sign_keyboard(&mut app);
        assert_eq!(app.audio.played_count(), before + 1, "sound 12 (`:90`)");
        assert!(app.front.is_none(), "no UIVirtualKeyboard (`:129-131`)");
        assert!(app.sign_editing(), "Main.editSign = true (`:95`)");
        assert!(app.sign_inline.is_some(), "the inline editor is live");
        // `Main.InputTextSign` (`Main.cs:20068`): `GetInputText(npcChatText, true)`.
        app.sign_inline_key(winit::keyboard::KeyCode::KeyX, Some("x"), false);
        assert_eq!(app.npc_chat_text, "storedx");
        app.sign_inline_key(winit::keyboard::KeyCode::NumpadEnter, None, false);
        assert_eq!(app.npc_chat_text, "storedx\n", "`:20069-20073` Enter -> '\\n'");
        assert_eq!(app.sign_edit_text(), "storedx\n", "the inline buffer is npcChatText");
        // The dialog's Save interaction submits the inline text: the rect walk
        // is the `hud_pointer()` space (scaled by 1 / UIScale 1.2).
        let labels = crate::ui::npc_chat::interactions(true, true);
        let (sw, sh) = app.hud_screen_size();
        let rects = crate::ui::npc_chat::interaction_rects(
            &app.lookups,
            glam::Vec2::new(sw, sh),
            &app.npc_chat_text,
            &labels,
        );
        app.mouse_pos = glam::Vec2::new(
            (rects[1][0] + 2.5) * 1.2,
            (rects[1][1] + 2.5) * 1.2,
        );
        app.ui_left_press = true;
        app.handle_npc_chat_clicks();
        assert!(!app.ui_left_press, "the Save press is consumed");
        assert!(!app.sign_editing(), "SubmitSignText closed the inline editor");
        assert!(app.sign_inline.is_none());
        assert_eq!(
            store::get(&app.world.signs, 0).unwrap().text,
            "storedx\n",
            "`:41778` Sign.TextSign wrote the inline text"
        );
        assert_eq!(app.player.as_ref().unwrap().sign, 0, "the sign stays open");
        // Re-open (the Edit click opens the inline editor again) and Escape:
        // `InputTextSignCancel` (`Main.cs:20074-20077`, `:20097-20106`).
        open_sign_keyboard(&mut app);
        assert!(app.sign_inline.is_some());
        app.sign_inline_key(winit::keyboard::KeyCode::KeyY, Some("y"), false);
        assert_eq!(app.npc_chat_text, "storedx\ny");
        app.sign_inline_key(winit::keyboard::KeyCode::Escape, None, false);
        assert!(!app.sign_editing(), "`:20076` InputTextSignCancel");
        assert!(app.sign_inline.is_none());
        assert!(app.front.is_none());
        assert_eq!(app.sign_cancel_cache, "storedx\ny", "CacheCanceledInput(1)");
        assert_eq!(app.npc_chat_text, "storedx\n", "`:20104` re-read the record");
        assert_eq!(
            store::get(&app.world.signs, 0).unwrap().text,
            "storedx\n",
            "the cancel never writes"
        );
    }

    /// A10-0068 — the inline editor's held-Backspace machine
    /// (`Main.cs:20369-20392`): the press edge trims `npcChatText` once, 15
    /// held passes seed the counter and the 16th fires; the default 720-px
    /// headless height still mounts the ctx-1 keyboard (no inline latch).
    #[test]
    fn a10_0068_inline_sign_backspace_machine_and_tall_screen_keyboard() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut tall = sign_app();
        // 1280x720 @ UIScale 1.0 -> 720 > 700: the keyboard front (A10-0068 gate).
        assert!(can_show_sign_keyboard(&tall));
        assert!(try_open_sign_at_cursor(&mut tall, click(20, 30)));
        open_sign_keyboard(&mut tall);
        assert!(tall.sign_inline.is_none(), "the gate keeps the tall screen path");
        assert!(
            matches!(tall.front.as_ref(), Some(FrontScreen::Keyboard(s)) if s.tail == KeyboardTail::SignEdit),
            "the ctx-1 keyboard session is mounted"
        );
        // Short screen: the inline editor + its Backspace machine.
        let mut app = sign_app();
        assert!(try_open_sign_at_cursor(&mut app, click(20, 30)));
        app.settings.ui_scale = 1.2; // 600 logical
        assert!(!can_show_sign_keyboard(&app));
        open_sign_keyboard(&mut app);
        assert!(app.sign_inline.is_some());
        app.npc_chat_text = "abc".into();
        app.physical_keys.insert(winit::keyboard::KeyCode::Backspace);
        app.sign_inline_tick();
        assert_eq!(app.npc_chat_text, "ab", "the press edge trims once");
        for _ in 0..15 {
            app.sign_inline_tick();
        }
        assert_eq!(app.npc_chat_text, "ab", "15 held frames seed the counter");
        app.sign_inline_tick();
        assert_eq!(app.npc_chat_text, "a", "the 16th held frame fires");
        app.physical_keys.remove(&winit::keyboard::KeyCode::Backspace);
        app.sign_inline_tick();
        assert_eq!(app.npc_chat_text, "a", "release never trims");
        // IME commit appends to the inline `npcChatText` (`Main.cs:20068`).
        app.chat_ime_event(winit::event::Ime::Commit("z".into()));
        assert_eq!(app.npc_chat_text, "az");
    }
}
