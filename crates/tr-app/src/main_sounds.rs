//! W4-g22 — the Main.cs `PlaySound` census, batch 2 of 3 (code-only).
//!
//! The lane split is line-order thirds over the **272** `SoundEngine.PlaySound`
//! call sites of `decompiled/Terraria/Main.cs` (recursive `Select-String
//! "SoundEngine\.PlaySound"`): g21 owns sites 1-90 (`:3456`-`:45076`), **g22
//! owns sites 91-180 (`:45085`-`:51054`)**, g23 owns sites 181-272
//! (`:51067`-`:68097`). At probe time neither co-lane had pushed a claim
//! (`git ls-remote --heads origin "*sounds-main*"` empty; both worktrees clean
//! at the wave-3 base `a725acb0`), so the thirds are computed from the raw
//! line-ordered site list, not from a shared ledger.
//!
//! This module ports the *pure* halves of the g22 window that have no live
//! Rust seam yet — the hair-window scroll machine (`Main.DrawHairWindow`,
//! `Main.cs:44856-45294`), the clothes-window open/cancel/save state machine
//! (`Main.cs:45295-45356`), the builder-accessory toggle cycles
//! (`Main.DrawBuilderAccToggles`, `Main.cs:48665-48917`) and the world-select /
//! delete-world cue arms (`Main.cs:50963-51057`). The menu cue ids 10/11/12
//! ride the existing audio seams (`Menu::pending_cue` drained by `app/loop.rs`,
//! `Audio::play`, `Audio::play_menu` for the id-12 ticks) — EXCEPT the clothes
//! save's case-7 Grab: its faithful facade is `Audio::play_grab_sound(-1.0,
//! -1.0, rng)`, which owns the one `Main.rand.Next(-10, 11)` pitch draw
//! (`LegacySoundPlayer.cs:725`). `Audio::play_single_voice`/`Audio::play`
//! deliberately refuse case 7, and `chest::play_menu_sound` maps only
//! 10/11/12. The case-20 female-hit slot pick lives in
//! `audio::female_hit_play` (`sound::play_sound(20)` then one `Next(3)`), not
//! as a pure helper here. The in-game windows themselves stay unported (the
//! dresser UI is the documented `chest.rs` out-of-scope, the stylist hair
//! window has no screen), so their machines land unwired behind witnesses, the
//! `npc_ai_style59` precedent.
//!
//! Census overlap (read this before trusting the lane split): the ported
//! windows reach past both lane edges. The hair-window wheel/arrow cues
//! (`:44883`/`:44888`/`:44907`/`:44921` = sites 84-87) are g21's, and the
//! menuMode 11 settings hub (`:51085`-`:51135` = sites 182-189) is g23's; the
//! remaining g22 sites stay unported here and are other shards' business.
#![allow(dead_code)] // wiring deferred - the in-game windows land with their UI waves
//!
//! RNG: every g22 site is a draw-free legacy id (10/11/12 menu, 7 grab,
//! 20 female hit) EXCEPT the case-7 grab pitch
//! (`LegacySoundPlayer.cs:725`, one `Main.rand.Next(-10, 11) * 0.01`), the
//! case-20 `Next(3)` slot pick (`:913`) and the case-1 `Next(3)` slot pick
//! (`:505`). The menu ids 10/11 draw nothing
//! (`:750-769`); id 12 draws nothing and gates on
//! `FocusHelper.AllowInputProcessing` (`:770-782`) — `Audio::play_single_voice`
//! mirrors the gate by refusing `Menu_Tick` when the listener's
//! `quiet_ambient_sounds` (`!window_focused`) is set (AUDIT-3 c0455). No
//! gameplay stream is touched by this batch: the two drawing cases keep
//! their rolls on the caller's stream behind the audibility gate, and the
//! unwired machines draw nothing at all.

/// `Main.DrawHairWindow`'s scroll state (`Main.cs:44873-44933`): the wheel
/// steps `hairStart` by 5 per 120-delta notch (one sound 12 per notch,
/// `:44883`/`:44888`), the left/right buttons step by 15 on the press edge
/// (`:44906`/`:44920`, one sound 12 each), and the tail clamps
/// `hairStart` into `[0, count - 15]` (`:44926-44933`). Returns
/// `(new_start, tick_count)` — the C# plays the cue inside the loop/branch,
/// so the count is the number of `PlaySound(12)` sites hit, in order.
///
/// `wheel_delta` is `PlayerInput.ScrollWheelDelta` (`:44875` divides by 120
/// and negates); the button edges are the `mouseLeftRelease && mouseLeft`
/// reads of `:44904`/`:44918` — only the hover rect and the edge are the
/// caller's. The `hairStart >= 1` / `hairStart + 15 < count` visibility arms
/// (`:44899`, `:44912`) are evaluated HERE, after the wheel and the left step
/// have moved `hairStart`, in the C# order: on a frame where the wheel lands
/// on 0 (or on the last page) an arrow edge is ignored exactly as the C# would
/// ignore it, because that arrow is not even drawn (`:44900`/`:44913`).
pub fn hair_window_scroll(
    hair_start: i32,
    count: i32,
    wheel_delta: i32,
    wheel_over_panel: bool,
    left_button_edge: bool,
    right_button_edge: bool,
) -> (i32, u32) {
    let mut start = hair_start;
    let mut ticks = 0u32;
    // `:44873-44891`: the wheel only acts while the pointer is inside the
    // HairStyleBack rect; `num7 = -(delta / 120)`, one 5-step + one cue per
    // unit, sign-strided (`num8 = Math.Sign(num7)`).
    if wheel_over_panel {
        let mut num7 = -(wheel_delta / 120);
        let num8 = num7.signum();
        while num7 != 0 {
            if num7 < 0 {
                start -= 5; // `:44882`
            } else {
                start += 5; // `:44887`
            }
            ticks += 1; // `PlaySound(12)` `:44883`/`:44888`
            num7 -= num8; // `:44890`
        }
    }
    // `:44899-44911`: the left button draws only at `hairStart >= 1`; its
    // press edge steps -15 and plays 12. The gate reads the start the wheel
    // just wrote.
    if left_button_edge && start >= 1 {
        start -= 15; // `:44906`
        ticks += 1; // `:44907`
    }
    // `:44912-44924`: the right button draws only at `hairStart + 15 < count`;
    // the gate reads the start the wheel and the left step just wrote.
    if right_button_edge && start + 15 < count {
        start += 15; // `:44920`
        ticks += 1; // `:44921`
    }
    // `:44926-44933`: the clamp tail — upper first, then lower, no cues.
    if start + 15 >= count {
        start = count - 15;
    }
    if start < 0 {
        start = 0;
    }
    (start, ticks)
}

/// `Main.DrawHairWindow`'s hair-cell pick (`Main.cs:45265-45273`): the hover
/// rect test plus the `mouseLeft && mouseLeftRelease` edge. Returns `true`
/// when the pick fires — the caller writes `player.hair = style`, consumes
/// the release (`:45271`) and plays sound 12 (`:45273`). The rect is the
/// 52x52 `InventoryBack` cell at `(x, y)`; the C# compares are strict on all
/// four edges (`:45265`).
pub fn hair_cell_pick(
    mouse: [f32; 2],
    cell: [f32; 2],
    cell_w: f32,
    cell_h: f32,
    left_down: bool,
    left_release: bool,
) -> bool {
    mouse[0] > cell[0]
        && mouse[0] < cell[0] + cell_w
        && mouse[1] > cell[1]
        && mouse[1] < cell[1] + cell_h
        && left_down
        && left_release
}

/// The clothes-window state machine's sound decisions
/// (`Main.OpenClothesWindow`/`CancelClothesWindow`/`SaveClothesWindow`,
/// `Main.cs:45295-45356`). The window itself is unported (the dresser UI is
/// `chest.rs`'s documented out-of-scope); these are the pure cue arms the
/// wiring wave will call.
///
/// `open_clothes_window` (`:45295-45322`): an already-open window routes to
/// `CancelClothesWindow()` (`:45299`, the loud cancel — sound 11) and
/// returns; otherwise the open plays sound 10 (`:45307`). Returns the cue
/// id, or `None` never (both arms play).
pub fn open_clothes_window_cue(already_open: bool) -> u32 {
    if already_open {
        11 // `:45299` -> `CancelClothesWindow(quiet: false)` -> `:45331`
    } else {
        10 // `:45307`
    }
}

/// `Main.CancelClothesWindow` (`:45324-45347`): the close plays sound 11
/// (`:45331`) only when the window was open AND `!quiet` (`:45326-45332`);
/// the colour restore runs regardless of `quiet` but only while open.
pub fn cancel_clothes_window_cue(open: bool, quiet: bool) -> Option<u32> {
    if open && !quiet {
        Some(11)
    } else {
        None
    }
}

/// `Main.SaveClothesWindow` (`:45349-45355`): the save plays sound 7 (the
/// Grab cue, `:45352`) unconditionally — no open gate, the C# has none.
///
/// The 7 is NOT a menu cue: it must ride `Audio::play_grab_sound(-1.0, -1.0,
/// rng)` — the one `Main.rand.Next(-10, 11)` pitch draw of
/// `LegacySoundPlayer.cs:725` after the attenuation gate — not
/// `Menu::pending_cue`/`Audio::play` (whose `play_single_voice` refuses
/// Grab). Id 7 rolls `Main.rand`, so the caller's stream is hit exactly once.
pub fn save_clothes_window_cue() -> u32 {
    7
}

/// `Main.DrawClothesWindow`'s two click arms — the colour-slot cell pick
/// (`Main.cs:45699-45707`, sound 12 at `:45703`) and the player-dummy cycle
/// (`:45776-45781`, sound 12 at `:45779`): both fire iff the rect hit holds
/// AND `mouseLeft && mouseLeftRelease`, then consume the release. The rect
/// tests differ — the slot cell is four STRICT compares (`:45699`), the
/// dummy is `Rectangle.Contains` (`:45417`, inclusive left/top) — so the
/// caller computes `over` with the right shape; the cue decision is shared.
pub fn clothes_window_click(over: bool, left_down: bool, left_release: bool) -> bool {
    over && left_down && left_release
}

/// `Main.DrawBuilderAccToggles`' per-slot click cycles (`Main.cs:
/// 48665-48917`). `slot` is the C# `num3` (the `i - 2` remap with 0->8,
/// 1->9, `:48686-48695`); `status` is `builderAccStatus[num3]`. Returns the
/// new status when the click toggles (each toggle plays sound 12 and
/// consumes the release), `None` when the slot has no click arm.
///
/// The binary slots 8 (wire mode, `:48709-48714`), 0 (ruler line,
/// `:48729-48734`), 1 (ruler grid, `:48749-48754`), 3 (paint sprayer,
/// `:48769-48774`) and 2 (actuation device, `:48789-48794`) flip 0<->1.
/// The wire-brightness slots 4/5/6/7/9 (`:48809-48818`) increment and wrap
/// at **3** (`>= 3 -> 0`, the C# quirk — the tooltip's "Hidden" state 3 is
/// unreachable through the cycle). Slot 11 `continue`s (`:48886-48887`).
/// The visibility gates (`InfoAccMechShowWires`, `rulerLine`, `rulerGrid`,
/// `autoPaint`, `autoActuator`) are the caller's — a hidden slot never
/// reaches the click.
pub fn builder_acc_toggle(slot: i32, status: i32) -> Option<i32> {
    match slot {
        8 | 0 | 1 | 3 | 2 => Some(if status == 0 { 1 } else { 0 }),
        4 | 5 | 6 | 7 | 9 => {
            let next = status + 1; // `:48877`
            Some(if next >= 3 { 0 } else { next }) // `:48878-48881`
        }
        _ => None, // `:48886` case 11 + the default fall-through
    }
}

/// `Main.DrawInfoAccs`' hideInfo toggle (`Main.cs:48508-48512`): the press
/// edge flips `hideInfo[num23]` and plays sound 12 (`:48510`), consuming the
/// release (`:48511`). `num23` is the icon index with the C#'s 8->7 remap
/// (`:48492-48495`). Pure flip — the cue is the constant 12.
pub fn info_acc_hide_toggle(hidden: bool) -> bool {
    !hidden // `:48512`
}

/// The menuMode 2 gender toggle's cue + state decision (`Main.cs:
/// 50387-50397`): the male->female arm plays case 20 (`:50391`) and sets
/// `Male = false`; the female->male arm plays case 1 (`:50396`) and sets
/// `Male = true`. Returns `(new_male, cue_id)`. The `Player.Male` setter
/// remaps `skinVariant` to the alt-gender reference (`Player.cs:
/// 3392-3412`) — the caller applies it through `char_creation::set_male`.
/// Both plays are unpositioned previews (`PlayVoicePreview` parks the
/// player at `(-1, -1)`,
/// `GameContent/UI/States/UICharacterCreation.cs:1544-1545`); the case-20
/// slot pick is the `audio::female_hit_play` tail (`sound::play_sound(20)`
/// + ONE `Next(3)`, `LegacySoundPlayer.cs:911-923`) and the case-1 pick is
/// `sound::player_hit_case1`, each ONE `Next(3)` on the caller's stream
/// AFTER the audibility gate.
pub fn gender_toggle_cue(male: bool) -> (bool, u32) {
    if male {
        (false, 20) // `:50391-50392`
    } else {
        (true, 1) // `:50396-50397`
    }
}

/// The menuMode 2 Randomize row's hair pick (`Main.cs:50421-50422`): the
/// row plays 12 (`:50421`) then `Main.rand.Next(51)` (`:50422`) — the
/// legacy 51-hair pool, NOT the 888 screen's 213-id `AvailableHairstyles`
/// (`GameContent/UI/States/UICharacterCreation.cs:1571`). Returns the hair
/// id; the cue is the constant 12 the caller plays BEFORE the draw (the C#
/// order: sound, then
/// the roll chain `:50422-50451`). The rest of the chain (the `randColor`
/// draws, the `Next(60, 120)` skin tint, the `Next(PlayerVariantID.Count)`
/// variant) is the caller's — this helper pins only the g22 site's own
/// `Next(51)` slot.
pub fn randomize_hair_legacy(rng: &mut dyn FnMut(i32) -> i32) -> i32 {
    rng(51) // `:50422`
}

/// `Main.randColor` (`Main.cs:49207-49218`): the rejection-sampled colour
/// the Randomize chain draws — three `Next(256)` channels, re-rolled while
/// `r + g + b <= 150` (`:49212`), returned as `(r, g, b, 255)`. Each
/// rejection consumes THREE draws on the caller's stream; the loop is
/// unbounded in the C# (the `<= 150` gate rejects roughly 1 in 29 rolls, ~3.5%).
pub fn rand_color_legacy(rng: &mut dyn FnMut(i32) -> i32) -> [u8; 4] {
    loop {
        let r = rng(256); // `:49214`
        let g = rng(256); // `:49215`
        let b = rng(256); // `:49216`
        if r + g + b > 150 {
            return [r as u8, g as u8, b as u8, 255]; // `:49218`
        }
    }
}

/// The menuMode 17 hair-cycle row's step (`Main.cs:50589-50606`): the
/// forward row (`selectedMenu == 0`) plays 12 and increments `hair`,
/// wrapping at `count` (`:50592-50596`); the back row (`selectedMenu2 ==
/// 0`, the gamepad/secondary cursor) plays 12 and decrements, wrapping to
/// `count - 1` (`:50601-50604`). `count` is the legacy `num15 = 51`
/// (`:50584`). Returns the new hair id; the cue is the constant 12.
pub fn hair_cycle_legacy(hair: i32, count: i32, forward: bool) -> i32 {
    if forward {
        let next = hair + 1; // `:50592`
        if next >= count {
            0 // `:50595`
        } else {
            next
        }
    } else {
        let next = hair - 1; // `:50601`
        if next < 0 {
            count - 1 // `:50604`
        } else {
            next
        }
    }
}

/// `Main.CycleClothingStyle` (`Main.cs:53846-53907`): the menuMode 20
/// Style row (`:50551-50552`) and the clothes-window dummy cycle
/// (`:45779-45780`) advance `skinVariant` through the gender's variant order,
/// skipping the two DLC styles 10/11 (`IsValidPlayerStyle`, `:53855-53862`
/// — `(uint)(skinVariant - 10) <= 1` is false). The male order is
/// `{0, 1, 2, 3, 8, 10}` and the female `{4, 5, 6, 7, 9, 11}`
/// (`PlayerVariantID.cs` Sets ctor); the cycle wraps at the order's end
/// (`:53879-53886`/`:53899-53906`) and the `while (!IsValidPlayerStyle)`
/// loop (`:53849-53852`) skips 10/11 on landing. Returns the new variant.
/// NO RNG — the cycle is a pure table walk; the cue (12 at `:50551`, 12 at
/// `:45779`) is the caller's.
pub fn cycle_clothing_style(skin_variant: i32, male: bool) -> i32 {
    const MALE: [i32; 6] = [0, 1, 2, 3, 8, 10];
    const FEMALE: [i32; 6] = [4, 5, 6, 7, 9, 11];
    let order = if male { &MALE[..] } else { &FEMALE[..] };
    // `CycleClothingStyle_Inner` (`:53865-53907`): find the current index
    // (0 when absent — the C# `num` starts 0), step +1 with wrap.
    let inner = |variant: i32| -> i32 {
        let idx = order.iter().position(|&v| v == variant).unwrap_or(0);
        if idx == order.len() - 1 {
            order[0] // `:53881`/`:53901`
        } else {
            order[idx + 1] // `:53885`/`:53905`
        }
    };
    // `CycleClothingStyle` (`:53846-53853`): one inner step, then re-cycle
    // while `!IsValidPlayerStyle` (10/11 invalid, `:53855-53862`).
    let mut variant = inner(skin_variant);
    while matches!(variant, 10 | 11) {
        variant = inner(variant);
    }
    variant
}

/// The menuMode 2 char-creation row cues (`Main.cs:50331-50469`): the
/// legacy preview screen's per-row `PlaySound` ids, superseded by the 888
/// `UICharacterCreation` in the port (the rows are unwired — this pins the
/// census). Row indices are the C# `selectedMenu`:
///  * 0/1/2/3 — the Hair/Eyes/Skin/Clothes colour opens play 10
///    (`:50337`/`:50343`/`:50349`/`:50355`);
///  * 4 — the gender toggle plays 20 (male->female) or 1 (female->male)
///    (`:50391`/`:50396`), see [`gender_toggle_cue`];
///  * 5 — the difficulty open plays 10 (`:50416`, -> mode 222);
///  * 6 — the Create/name row plays 10 (`:50465`, -> mode 3);
///  * 7 — the Randomize row plays 12 (`:50421`);
///  * 8 — the Back row plays 11 (`:50460`, -> mode 1).
/// Returns `[row_cue, back_cue]` in play order: the row cue, or `None` for
/// the gender row (its cue is gender-dependent — the caller uses
/// [`gender_toggle_cue`]); and the Back cue 11 of the arm
/// `(selectedMenu == 8) | flag5` (`:50457`). That Back arm is an `if` sitting
/// BELOW the row blocks (`:50457` follows the row-7 block `:50419`), so the
/// `flag5` shortcut co-fires 11 with any row cue in the same frame — rows
/// 0-5/7 keep their id — except the Create row 6, which is the Back arm's
/// `else if` (`:50463`) and is therefore suppressed by `flag5`. The caller
/// clears `flag5` when it plays the Back cue (`:50459`).
pub fn char_creation_row_cue(row: i32, flag5: bool) -> [Option<u32>; 2] {
    let back = if row == 8 || flag5 { Some(11) } else { None }; // `:50457-50460`
    let cue = match row {
        0 | 1 | 2 | 3 => Some(10), // `:50337`/`:50343`/`:50349`/`:50355`
        4 => None,                 // gender-dependent, `:50391`/`:50396`
        5 => Some(10),             // `:50416`
        // `:50463-50465` — the Create row is the Back arm's `else if`, so the
        // `flag5` shortcut suppresses it.
        6 if !flag5 => Some(10),
        7 => Some(12),             // `:50421`
        _ => None,                 // row 8 is the Back arm above; row 6 + flag5
    };
    [cue, back]
}

/// The menuMode 222 difficulty-select row cues (`Main.cs:50471-50515`):
/// the three difficulty rows (Classic/Mediumcore/Hardcore, `selectedMenu`
/// 1/2/3) set `PendingPlayer.difficulty` and return to mode 2 with NO
/// `PlaySound` — the C# block has none. Returns `None` for every row (the
/// census pin: the difficulty select is silent, unlike the mode-2 row 5
/// open that plays 10).
pub fn difficulty_select_cue(_row: i32) -> Option<u32> {
    None // `:50500-50514` — no PlaySound in the block
}

/// The menuMode 20 clothes-colour row cues (`Main.cs:50516-50566`): the
/// four colour opens (Shirt/Undershirt/Pants/Shoes, `selectedMenu` 0/1/2/3)
/// play 10 (`:50522`/`:50528`/`:50534`/`:50541`); the Style cycle row
/// (`selectedMenu == 4`) plays 12 (`:50551`) then `CycleClothingStyle`;
/// the Back row (`selectedMenu == 5` | flag5) plays 11 (`:50546`).
/// Returns `[first, second]` in play order. The Back `if`
/// (`:50543`, `(selectedMenu == 5) | flag5`) is independent of the row
/// blocks and sits BETWEEN them: rows 0-3 (`:50519-50542`) cue before it and
/// the Style row (`:50549`) cues after it, so a `flag5` frame on row 4 plays
/// 11 then 12, and on rows 0-3/5 plays the row cue then 11.
pub fn clothes_colour_row_cue(row: i32, flag5: bool) -> [Option<u32>; 2] {
    let back = if row == 5 || flag5 { Some(11) } else { None }; // `:50543-50546`
    match row {
        0 | 1 | 2 | 3 => [Some(10), back], // `:50522`/`:50528`/`:50534`/`:50541`
        4 => [back, Some(12)],             // `:50551` — the Style cycle, after Back
        _ => [None, back],                 // row 5 (Back) + no-arm rows
    }
}

/// The menuMode 17 hair-style screen's *cycle* cue (`Main.cs:50589-50606`):
/// the forward cycle row (`selectedMenu == 0`) plays 12 (`:50591`) and the
/// back cycle row (`selectedMenu2 == 0`, the secondary/gamepad cursor) plays
/// 12 (`:50600`). Those two arms are one `if`/`else if` pair, so at most one
/// fires. The cycle itself is [`hair_cycle_legacy`]; the Back `if` that sits
/// below them is independent and lives in [`hair_style_screen_back_cue`].
/// `row` is the primary `selectedMenu`; `back_cycle` is the
/// `selectedMenu2 == 0` read.
pub fn hair_style_screen_cue(row: i32, back_cycle: bool) -> Option<u32> {
    if row == 0 {
        Some(12) // `:50591` — forward cycle
    } else if back_cycle {
        Some(12) // `:50600` — back cycle (selectedMenu2 == 0)
    } else {
        None
    }
}

/// The menuMode 17 hair-style screen's Back cue (`Main.cs:50607-50612`): the
/// `if ((selectedMenu == 2) | flag5)` stands below the cycle `if`/`else if`,
/// so it is independent — `selectedMenu == 2 && selectedMenu2 == 0` plays 12
/// (see [`hair_style_screen_cue`]) **and** 11 in the same frame, and `flag5`
/// (the Back shortcut) plays 11 on any row. Returns 11 for the Back row
/// (`selectedMenu == 2`) or on the `flag5` shortcut, else `None`; the caller
/// also clears `flag5` and returns to mode 2 (`:50609-50610`).
pub fn hair_style_screen_back_cue(row: i32, flag5: bool) -> Option<u32> {
    if row == 2 || flag5 {
        Some(11) // `:50611` — Back
    } else {
        None
    }
}

/// Both cue sites of the menuMode 17 hair-style screen, in play order
/// (`Main.cs:50589-50612`): the cycle cue 12 (at most one of the
/// `selectedMenu == 0` / `selectedMenu2 == 0` arms) and the independent Back
/// cue 11. Since the Back `if` is not part of the cycle `else if`, a
/// `selectedMenu == 2 && selectedMenu2 == 0` frame yields `[Some(12), Some(11)]`
/// — two cues in one frame — while `flag5` alone yields `[None, Some(11)]`.
pub fn hair_style_screen_ticks(row: i32, back_cycle: bool, flag5: bool) -> [Option<u32>; 2] {
    [
        hair_style_screen_cue(row, back_cycle),
        hair_style_screen_back_cue(row, flag5),
    ]
}

/// The legacy colour-screen Back rows (`Main.cs:50614-50757`): menuModes
/// 18/19/21/22/23/24 (the Eyes/Skin/Shirt/Undershirt/Pants/Shoes colour
/// pickers) each play 11 on Back (`selectedMenu == 2` | flag5) and return
/// to mode 2 (18/19) or mode 20 (21/22/23/24). The cue is the constant 11
/// for every one — the census pin (the screens are unwired, superseded by
/// the 888 HSL menu).
pub fn colour_screen_back_cue() -> u32 {
    11 // `:50635`/`:50659`/`:50683`/`:50707`/`:50731`/`:50755`
}

/// The menuMode -7 world-difficulty select's row cues (`Main.cs:
/// 50838-50905`): the three difficulty rows (Classic/Expert/Master,
/// `selectedMenu` 2/3/4) set `GameMode` and play 10 (`:50871`/`:50881`/
/// `:50891`) then open mode 7 (or -71 when `SettingsUnlock_WorldEvil`);
/// the Back row (`selectedMenu == 5` | flag5) plays 11 (`:50901`) and
/// returns to mode 16. `row` is the C# `selectedMenu`. Returns
/// `[row_cue, back_cue]` in play order; the Back arm is the last `else if` of
/// the same chain (`:50868-50903`), so a difficulty row WINS and never
/// co-fires Back, while any other row with `flag5` plays 11 alone.
pub fn world_difficulty_row_cue(row: i32, flag5: bool) -> [Option<u32>; 2] {
    match row {
        2 | 3 | 4 => [Some(10), None], // `:50871`/`:50881`/`:50891`
        _ if row == 5 || flag5 => [None, Some(11)], // `:50898-50901` — Back
        _ => [None, None],
    }
}

/// The menuMode -71 world-evil select's row cues (`Main.cs:50906-50952`):
/// the `num16` walk starts on the non-selectable title row 0 (`:50915-50918`),
/// so the three evil rows (Corruption/Crimson/Random, `WorldGenParam_Evil`
/// 0/1/-1) are `selectedMenu` 1/2/3 and play 10 (`:50923`/`:50931`/`:50939`)
/// then open mode 7; the Back row is `selectedMenu` 4 and plays 11 (`:50947`),
/// returning to mode -7. Row 0 is the title and never cues (`None`).
/// Returns `[row_cue, back_cue]` in play order; the Back `if`
/// (`:50944`, `(selectedMenu == 4) | flag5`) is independent of the three evil
/// rows, so `flag5` co-fires 11 after an evil row's 10.
pub fn world_evil_row_cue(row: i32, flag5: bool) -> [Option<u32>; 2] {
    let back = if row == 4 || flag5 { Some(11) } else { None }; // `:50944-50947`
    match row {
        1 | 2 | 3 => [Some(10), back], // `:50923`/`:50931`/`:50939`
        _ => [None, back],             // row 0 title / row 4 Back
    }
}

/// The menuMode 8 world-select scroll machine (`Main.cs:51008-51025`): the
/// up-arrow row (`selectedMenu == 0`, drawn only at `menuSkip > 0`) plays
/// 12 and steps `menuSkip -= 5`, clamping at 0 (`:51008-51016`); the
/// down-arrow row (`selectedMenu == 6`, drawn only at
/// `menuSkip < WorldList.Count - 7`) plays 12 and steps `menuSkip += 5`
/// (`:51017-51025`). The C# clamp quirk: the down-step's overflow guard
/// reads `PlayerList.Count - 7` (`:51021`) but clamps to
/// `WorldList.Count - 7` (`:51023`) — a vanilla bug the port keeps (the
/// two lists differ in length, so the guard can fire early/late). Returns
/// `(new_skip, tick_count)` — the cue count is the number of `PlaySound(12)`
/// sites hit (0 or 1; the rows are mutually exclusive `else if`).
/// `up_edge`/`down_edge` are the row activations (the caller gates on the
/// row's visibility); `world_count`/`player_count` are the two list lengths.
pub fn world_select_scroll(
    menu_skip: i32,
    world_count: i32,
    player_count: i32,
    up_edge: bool,
    down_edge: bool,
) -> (i32, u32) {
    let mut skip = menu_skip;
    let mut ticks = 0u32;
    if up_edge && skip > 0 {
        ticks += 1; // `:51010`
        skip -= 5; // `:51011`
        if skip < 0 {
            skip = 0; // `:51014`
        }
    } else if down_edge && skip < world_count - 7 {
        ticks += 1; // `:51019`
        skip += 5; // `:51020`
        // The C# quirk: the guard reads PlayerList, the clamp writes WorldList.
        if skip >= player_count - 7 {
            skip = world_count - 7; // `:51023`
        }
    }
    (skip, ticks)
}

/// The menuMode 8 world-select row cue (`Main.cs:51008-51037`): the scroll
/// rows' 12s (`:51010` up / `:51019` down, modelled by
/// [`world_select_scroll`]'s ticks), the Back row's 11 (`:51029`,
/// `(selectedMenu == 7) | flag5`, `flag5` cleared by the caller at
/// `:51028`) and the open-world 10 (`:51035`, `selectedMenu >= 0` ->
/// `selectedWorld = selectedMenu + menuSkip`, mode 9). The four arms are ONE
/// `if`/`else if` chain, so at most one cue fires per frame; `row` is the C#
/// `selectedMenu`.
///
/// The arrow arms carry their visibility gates: row 0 cues only at
/// `menuSkip > 0` (`:51008`) and row 6 only at
/// `menuSkip < WorldList.Count - 7` (`:51017`). C# fills rows 0..6 with
/// `WorldList[row + menuSkip].Name` and overwrites row 0/6 with the arrows only
/// when those gates hold (`:50974-51007`), so an arrow row whose gate fails IS
/// a live world row (row 0 at `menuSkip == 0` is `WorldList[0]`; row 6 on the
/// last page is the last world) and falling into the open arm below it is the
/// intended open-world action, not a phantom click.
pub fn world_select_row_cue(
    row: i32,
    flag5: bool,
    menu_skip: i32,
    world_count: i32,
) -> Option<u32> {
    if row == 0 && menu_skip > 0 {
        Some(12) // `:51010` — the up-arrow tick
    } else if row == 6 && menu_skip < world_count - 7 {
        Some(12) // `:51019` — the down-arrow tick
    } else if row == 7 || flag5 {
        Some(11) // `:51029` — Back (mode 6)
    } else if row >= 0 {
        Some(10) // `:51035` — open the selected world (mode 9)
    } else {
        None
    }
}

/// The menuMode 9 delete-world confirmation cues (`Main.cs:51046-51056`):
/// row 1 runs `EraseWorld(selectedWorld)` and plays 10 (`:51049`, mode 6);
/// row 2 (`| flag5`) plays 11 (`:51054`, mode 6). One `else if` chain — at
/// most one cue, and the Erase row beats the flag5 Back shortcut. `row` is
/// the C# `selectedMenu`; the confirmation's title row 0 is silent.
pub fn delete_world_row_cue(row: i32, flag5: bool) -> Option<u32> {
    if row == 1 {
        Some(10) // `:51049` — EraseWorld
    } else if row == 2 || flag5 {
        Some(11) // `:51054` — Back
    } else {
        None
    }
}

/// The menuMode 11 settings-hub rows (`Main.cs:51071-51139`): General
/// (`:51085` -> mode 112), Interface (`:51092` -> 1112), Video (`:51099` ->
/// 1111), Cursor (`:51113` -> 1125), Keybindings (`:51120` -> 1127),
/// Language (`:51127` -> 1213) all play 10 on the forward open; the Volume
/// row (`:51106` -> mode 26) is the 11 quirk (a forward open with the close
/// cue) and the Back row (`:51132-51135`, `(selectedMenu == 7) | flag5`)
/// plays 11 and saves. `row` is the C# `num20` walk (0 General,
/// 1 Interface, 2 Video, 3 Volume, 4 Cursor, 5 Keybindings, 6 Language,
/// 7 Back).
///
/// Not menuMode 112: that is the General *page* (`:51140-51235`), six toggle
/// rows that all play 12 plus its own Back 11 (`:51233`) — this table is the
/// hub it opens from. Returns `[row_cue, back_cue]` in play order; the hub's
/// Back arm is an independent `if` below the row arms, so `flag5` co-fires 11
/// with any row cue (including the Volume row's own 11).
///
/// The port's `Act::Nav` parent relation already wires these (batch 2); this
/// pins the census ids.
pub fn settings_page_row_cue(row: i32, flag5: bool) -> [Option<u32>; 2] {
    let back = if row == 7 || flag5 { Some(11) } else { None }; // `:51132-51135`
    let cue = match row {
        0 | 1 | 2 | 4 | 5 | 6 => Some(10), // `:51085`/`:51092`/`:51099`/`:51113`/`:51120`/`:51127`
        3 => Some(11),                     // `:51106` — the Volume quirk
        _ => None,                         // row 7 is the Back arm above
    };
    [cue, back]
}

/// `Main.DrawSettingButton`'s hover-enter cue (`Main.cs:46767-46847`): the
/// pointer entering the label rect plays ONE sound 12 (`:46827`) on the
/// `!mouseOver` edge, then latches `mouseOver = true`; leaving the rect
/// clears the latch with NO cue (`:46839-46842`). The `IgnoreMouseInterface`
/// gate (`:46823`) and the `!LocalPlayer.mouseInterface` rect gate
/// (`:46821`) are the caller's — `allowed` arrives false when either holds.
/// Returns `Some("Menu_Tick")` on the enter edge only.
pub fn settings_button_tick(over: bool, was_over: bool, allowed: bool) -> Option<&'static str> {
    if over && allowed && !was_over {
        Some("Menu_Tick") // `:46827`
    } else {
        None
    }
}

/// `Main.DrawClothesWindow`'s Change/Cancel text-button hover latch
/// (`Main.cs:45434-45452` / `:45492-45510`): entering the hovered rect plays
/// sound 12 once (`:45440` / `:45498`, gated on `!npcChatFocusN`), leaving
/// plays sound 12 once (`:45449` / `:45507`, gated on the latch being set).
/// Both edges cue; the steady states are silent. Returns the number of
/// `PlaySound(12)` sites hit (0 or 1). The Change arm's hover additionally
/// requires the dirty flag (`flag2`, `:45434`) and writes
/// `releaseUseItem = false` (`:45443`) — the caller's.
pub fn clothes_window_text_hover(hovered: bool, latched: bool) -> u32 {
    if hovered {
        if !latched {
            1 // `:45440` / `:45498`
        } else {
            0
        }
    } else if latched {
        1 // `:45449` / `:45507`
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ---- hair window scroll (Main.cs:44873-44933) -------------------------

    #[test]
    fn g22_the_wheel_steps_five_per_notch_with_one_tick_each() {
        // delta -240 -> num7 = 2 -> two +5 steps, two cues (:44887-44888).
        let (start, ticks) = hair_window_scroll(10, 100, -240, true, false, false);
        assert_eq!((start, ticks), (20, 2));
        // delta +120 -> num7 = -1 -> one -5 step, one cue (:44882-44883).
        let (start, ticks) = hair_window_scroll(10, 100, 120, true, false, false);
        assert_eq!((start, ticks), (5, 1));
    }

    #[test]
    fn g22_the_wheel_is_dead_outside_the_panel_rect() {
        // :44873's rect gate — no steps, no cues while the pointer is out.
        let (start, ticks) = hair_window_scroll(10, 100, -360, false, false, false);
        assert_eq!((start, ticks), (10, 0));
    }

    #[test]
    fn g22_the_buttons_step_fifteen_and_the_tail_clamps() {
        // Left edge at start 20: -15 -> 5 (:44906), one cue.
        assert_eq!(hair_window_scroll(20, 100, 0, false, true, false), (5, 1));
        // Right edge at start 80 with count 100: +15 -> 95, then the
        // 95 + 15 >= 100 clamp pins count - 15 = 85 (:44926-44929).
        assert_eq!(hair_window_scroll(80, 100, 0, false, false, true), (85, 1));
        // The lower clamp: start 5, left edge -> -10 -> 0 (:44930-44933).
        assert_eq!(hair_window_scroll(5, 100, 0, false, true, false), (0, 1));
    }

    #[test]
    fn g22_the_arrow_gates_read_the_start_the_wheel_just_wrote() {
        // The C# tests the arrow visibility AFTER the wheel moved hairStart
        // (:44899 / :44912 follow :44878), so an edge at a start the arrow
        // would not be drawn for is IGNORED — no step, no extra tick.
        // Left arrow at start 0 (not drawn): the edge does nothing.
        assert_eq!(hair_window_scroll(0, 100, 0, false, true, false), (0, 0));
        // Right arrow at the last page (85 + 15 >= 100): edge ignored.
        assert_eq!(hair_window_scroll(85, 100, 0, false, false, true), (85, 0));
        // The wheel lands on 0, then the left edge finds start < 1: one tick
        // (the wheel's), not two.
        assert_eq!(hair_window_scroll(5, 100, 120, true, true, false), (0, 1));
        // The wheel lands past the last page, so the right edge is dead:
        // one wheel tick, no arrow tick, then the clamp to 85.
        assert_eq!(hair_window_scroll(85, 100, -120, true, false, true), (85, 1));
    }

    #[test]
    fn g22_the_hair_cell_pick_needs_the_strict_rect_and_the_edge() {
        // :45265's four strict compares + :45269's mouseLeft && release.
        assert!(hair_cell_pick([30.0, 30.0], [20.0, 20.0], 52.0, 52.0, true, true));
        // On the edge is OUT (strict >).
        assert!(!hair_cell_pick([20.0, 30.0], [20.0, 20.0], 52.0, 52.0, true, true));
        // No release, no pick.
        assert!(!hair_cell_pick([30.0, 30.0], [20.0, 20.0], 52.0, 52.0, true, false));
    }

    // ---- clothes window (Main.cs:45295-45356) -----------------------------

    #[test]
    fn g22_the_clothes_open_plays_ten_and_the_reopen_cancels_loud() {
        assert_eq!(open_clothes_window_cue(false), 10); // :45307
        // :45299 routes an open window through CancelClothesWindow(false).
        assert_eq!(open_clothes_window_cue(true), 11);
    }

    #[test]
    fn g22_the_clothes_cancel_is_quiet_gated_and_the_save_grabs() {
        assert_eq!(cancel_clothes_window_cue(true, false), Some(11)); // :45331
        assert_eq!(cancel_clothes_window_cue(true, true), None); // :45329 quiet
        assert_eq!(cancel_clothes_window_cue(false, false), None); // :45326
        assert_eq!(save_clothes_window_cue(), 7); // :45352, unconditional
    }

    // ---- builder toggles (Main.cs:48665-48917) ----------------------------

    #[test]
    fn g22_the_binary_builder_slots_flip_zero_one() {
        for slot in [8, 0, 1, 3, 2] {
            assert_eq!(builder_acc_toggle(slot, 0), Some(1));
            assert_eq!(builder_acc_toggle(slot, 1), Some(0));
            // The C# ternary is `== 0 ? 1 : 0` — any nonzero collapses to 0.
            assert_eq!(builder_acc_toggle(slot, 2), Some(0));
        }
    }

    #[test]
    fn g22_the_wire_brightness_slots_wrap_at_three_not_four() {
        for slot in [4, 5, 6, 7, 9] {
            assert_eq!(builder_acc_toggle(slot, 0), Some(1));
            assert_eq!(builder_acc_toggle(slot, 1), Some(2));
            // :48878's `>= 3` — state 2 increments to 3 then wraps to 0,
            // so the tooltip's "Hidden" (3) is unreachable by clicking.
            assert_eq!(builder_acc_toggle(slot, 2), Some(0));
        }
        assert_eq!(builder_acc_toggle(11, 0), None); // :48886 continue
        assert_eq!(builder_acc_toggle(10, 0), None); // no arm
    }

    #[test]
    fn g22_the_info_acc_hide_flip_is_a_plain_not() {
        assert!(info_acc_hide_toggle(false)); // :48512
        assert!(!info_acc_hide_toggle(true));
    }

    // ---- settings button hover (Main.cs:46767-46847) ---------------------

    #[test]
    fn g22_the_settings_button_ticks_once_on_the_enter_edge() {
        // :46825-46830: the enter edge plays 12 and latches.
        assert_eq!(settings_button_tick(true, false, true), Some("Menu_Tick"));
        // Steady hover: no repeat (:46825's `!mouseOver` gate).
        assert_eq!(settings_button_tick(true, true, true), None);
        // Leave: the latch clears with NO cue (:46839-46842).
        assert_eq!(settings_button_tick(false, true, true), None);
        assert_eq!(settings_button_tick(false, false, true), None);
        // IgnoreMouseInterface / mouseInterface: no cue (:46821/:46823).
        assert_eq!(settings_button_tick(true, false, false), None);
    }

    // ---- clothes-window text hover (Main.cs:45434-45510) -----------------

    #[test]
    fn g22_the_clothes_text_buttons_tick_both_edges() {
        // Enter while unlatched: one cue (:45440/:45498).
        assert_eq!(clothes_window_text_hover(true, false), 1);
        // Steady hover: silent.
        assert_eq!(clothes_window_text_hover(true, true), 0);
        // Leave while latched: one cue (:45449/:45507).
        assert_eq!(clothes_window_text_hover(false, true), 1);
        assert_eq!(clothes_window_text_hover(false, false), 0);
    }

    #[test]
    fn g22_the_clothes_clicks_need_the_rect_and_the_press_edge() {
        // :45699/:45776: rect + mouseLeft + mouseLeftRelease.
        assert!(clothes_window_click(true, true, true));
        assert!(!clothes_window_click(false, true, true));
        assert!(!clothes_window_click(true, true, false));
        assert!(!clothes_window_click(true, false, true));
    }

    // ---- char-creation legacy preview (Main.cs:50387-50605) --------------

    #[test]
    fn g22_the_gender_toggle_splits_case20_and_case1() {
        // male->female: case 20, Male=false (:50391-50392).
        assert_eq!(gender_toggle_cue(true), (false, 20));
        // female->male: case 1, Male=true (:50396-50397).
        assert_eq!(gender_toggle_cue(false), (true, 1));
    }

    #[test]
    fn g22_the_legacy_randomize_hair_draws_next51_not_next213() {
        // :50422 — the legacy pool is 51, NOT the 888 screen's 213.
        let mut draws = Vec::new();
        let hair = randomize_hair_legacy(&mut |max| {
            draws.push(max);
            50
        });
        assert_eq!(hair, 50);
        assert_eq!(draws, vec![51]);
    }

    #[test]
    fn g22_rand_color_rejects_until_the_sum_exceeds_150() {
        // :49212 — three Next(256) per attempt, re-roll while sum <= 150.
        let mut rolls = [10, 20, 30, /* sum 60 <= 150: reject */ 100, 100, 100];
        let mut i = 0;
        let mut draws = 0;
        let c = rand_color_legacy(&mut |_| {
            let v = rolls[i];
            i += 1;
            draws += 1;
            v
        });
        assert_eq!(c, [100, 100, 100, 255]);
        assert_eq!(draws, 6, "two attempts, three draws each");
        // The boundary: sum exactly 150 is rejected (<= 150).
        let mut rolls = [50, 50, 50, /* 150: reject */ 50, 50, 51];
        let mut i = 0;
        let c = rand_color_legacy(&mut |_| {
            let v = rolls[i];
            i += 1;
            v
        });
        assert_eq!(c, [50, 50, 51, 255], "151 passes");
    }

    #[test]
    fn g22_the_hair_cycle_wraps_at_the_legacy_51_pool() {
        // Forward (:50592-50596): increment, wrap at count.
        assert_eq!(hair_cycle_legacy(0, 51, true), 1);
        assert_eq!(hair_cycle_legacy(50, 51, true), 0);
        // Back (:50601-50604): decrement, wrap to count-1.
        assert_eq!(hair_cycle_legacy(1, 51, false), 0);
        assert_eq!(hair_cycle_legacy(0, 51, false), 50);
    }

    #[test]
    fn g22_the_clothing_cycle_walks_the_gender_order_and_skips_dlc() {
        // Male order {0,1,2,3,8,10}: 3 -> 8 (:53885).
        assert_eq!(cycle_clothing_style(3, true), 8);
        // 8 -> 10 is invalid (DLC), re-cycle 10 -> 0 (:53849-53852).
        assert_eq!(cycle_clothing_style(8, true), 0);
        // The wrap: the last valid male is 8 (10 skipped), so 8 wraps to 0.
        // Female order {4,5,6,7,9,11}: 7 -> 9.
        assert_eq!(cycle_clothing_style(7, false), 9);
        // 9 -> 11 invalid, re-cycle 11 -> 4.
        assert_eq!(cycle_clothing_style(9, false), 4);
        // An absent variant starts at index 0 (:53869 num=0 / :53889 num2=0), steps to [1].
        assert_eq!(cycle_clothing_style(99, true), 1);
    }

    // ---- char-creation row cues (Main.cs:50331-50566) --------------------

    #[test]
    fn g22_the_mode2_rows_cue_ten_twelve_eleven_and_gender_splits() {
        // The four colour opens play 10 (:50337/:50343/:50349/:50355).
        for row in 0..4 {
            assert_eq!(char_creation_row_cue(row, false), [Some(10), None]);
        }
        // The gender row is gender-dependent (None here; gender_toggle_cue).
        assert_eq!(char_creation_row_cue(4, false), [None, None]);
        // Difficulty open 10 (:50416), Create/name 10 (:50465).
        assert_eq!(char_creation_row_cue(5, false), [Some(10), None]);
        assert_eq!(char_creation_row_cue(6, false), [Some(10), None]);
        // Randomize 12 (:50421), Back 11 (:50460).
        assert_eq!(char_creation_row_cue(7, false), [Some(12), None]);
        assert_eq!(char_creation_row_cue(8, false), [None, Some(11)]);
        assert_eq!(char_creation_row_cue(9, false), [None, None]);
        // The flag5 shortcut (:50457) is an `if` below the row blocks, so it
        // co-fires 11 AFTER the row cue — except the Create row 6, which is
        // the Back arm's `else if` (:50463) and is therefore suppressed.
        assert_eq!(char_creation_row_cue(7, true), [Some(12), Some(11)]);
        assert_eq!(char_creation_row_cue(0, true), [Some(10), Some(11)]);
        assert_eq!(char_creation_row_cue(6, true), [None, Some(11)]);
    }

    #[test]
    fn g22_the_difficulty_select_is_silent() {
        // :50500-50514 — the mode-222 block has NO PlaySound.
        for row in 1..4 {
            assert_eq!(difficulty_select_cue(row), None);
        }
    }

    #[test]
    fn g22_the_mode20_colour_rows_cue_ten_and_the_style_cycle_twelve() {
        // The four colour opens play 10 (:50522/:50528/:50534/:50541).
        for row in 0..4 {
            assert_eq!(clothes_colour_row_cue(row, false), [Some(10), None]);
        }
        // Style cycle 12 (:50551), Back 11 (:50546).
        assert_eq!(clothes_colour_row_cue(4, false), [None, Some(12)]);
        assert_eq!(clothes_colour_row_cue(5, false), [None, Some(11)]);
        assert_eq!(clothes_colour_row_cue(6, false), [None, None]);
        // The Back `if` (:50543) sits BETWEEN the rows and the Style block:
        // with flag5 on row 4 the frame plays 11 then 12, on row 1 it plays
        // 10 then 11.
        assert_eq!(clothes_colour_row_cue(4, true), [Some(11), Some(12)]);
        assert_eq!(clothes_colour_row_cue(1, true), [Some(10), Some(11)]);
        assert_eq!(clothes_colour_row_cue(6, true), [None, Some(11)]);
    }

    // ---- hair-style screen + colour Backs + world creation (151-165) -----

    #[test]
    fn g22_the_hair_style_screen_cycles_tick_and_back_closes() {
        // Forward cycle row 0 plays 12 (:50591).
        assert_eq!(hair_style_screen_cue(0, false), Some(12));
        // Back cycle (selectedMenu2 == 0) plays 12 (:50600).
        assert_eq!(hair_style_screen_cue(1, true), Some(12));
        // Back row 2 plays 11 — from the INDEPENDENT `if (selectedMenu == 2
        // | flag5)` below the cycle else-if (`:50607-50612`), i.e. the back
        // cue, not the cycle cue (which is None on row 2).
        assert_eq!(hair_style_screen_cue(2, false), None);
        assert_eq!(hair_style_screen_back_cue(2, false), Some(11));
        // A `selectedMenu == 2 && selectedMenu2 == 0` frame yields BOTH cues.
        assert_eq!(
            hair_style_screen_ticks(2, true, false),
            [Some(12), Some(11)]
        );
        // The forward row wins over the back-cycle read (the C# else-if).
        assert_eq!(hair_style_screen_cue(0, true), Some(12));
        assert_eq!(hair_style_screen_cue(1, false), None);
    }

    #[test]
    fn g22_the_colour_screen_backs_all_close_with_eleven() {
        // :50635/:50659/:50683/:50707/:50731/:50755 — every colour picker
        // Back plays 11.
        assert_eq!(colour_screen_back_cue(), 11);
    }

    #[test]
    fn g22_the_world_difficulty_rows_cue_ten_and_back_eleven() {
        // Classic/Expert/Master (rows 2/3/4) play 10 (:50871/:50881/:50891).
        for row in 2..5 {
            assert_eq!(world_difficulty_row_cue(row, false), [Some(10), None]);
        }
        // Back (row 5) plays 11 (:50901).
        assert_eq!(world_difficulty_row_cue(5, false), [None, Some(11)]);
        assert_eq!(world_difficulty_row_cue(0, false), [None, None]);
        // The Back arm is the chain's last `else if` (:50898), so a difficulty
        // row wins and never co-fires Back — even with flag5.
        assert_eq!(world_difficulty_row_cue(3, true), [Some(10), None]);
        assert_eq!(world_difficulty_row_cue(0, true), [None, Some(11)]);
    }

    #[test]
    fn g22_the_world_evil_rows_cue_ten_and_back_eleven() {
        // `num16` starts on the title row 0 (`:50915-50918`), so the three
        // evil rows are selectedMenu 1/2/3 and play 10
        // (`:50923`/`:50931`/`:50939`).
        for row in 1..4 {
            assert_eq!(
                world_evil_row_cue(row, false),
                [Some(10), None],
                "evil row {row}"
            );
        }
        // Back (row 4) plays 11 (:50947).
        assert_eq!(world_evil_row_cue(4, false), [None, Some(11)]);
        assert_eq!(
            world_evil_row_cue(0, false),
            [None, None],
            "the title row never cues"
        );
        assert_eq!(world_evil_row_cue(5, false), [None, None]);
        // The Back `if` (:50944) is independent of the three evil rows, so
        // flag5 adds 11 after an evil row's 10.
        assert_eq!(world_evil_row_cue(2, true), [Some(10), Some(11)]);
        assert_eq!(world_evil_row_cue(0, true), [None, Some(11)]);
    }

    // ---- world-select scroll + settings rows (166-180) -------------------

    #[test]
    fn g22_the_world_scroll_steps_five_and_clamps_at_zero() {
        // Up-arrow at skip 10: -5 -> 5, one cue (:51010-51011).
        assert_eq!(world_select_scroll(10, 20, 20, true, false), (5, 1));
        // Up-arrow at skip 3: -5 -> -2 -> clamp 0 (:51012-51014).
        assert_eq!(world_select_scroll(3, 20, 20, true, false), (0, 1));
        // Up-arrow at skip 0: the row is not drawn (skip > 0 gate) — no cue.
        assert_eq!(world_select_scroll(0, 20, 20, true, false), (0, 0));
    }

    #[test]
    fn g22_the_world_scroll_down_keeps_the_playerlist_guard_quirk() {
        // Down-arrow at skip 0 with 20 worlds: +5 -> 5, one cue (:51019-51020).
        // The guard reads player_count - 7 = 13; 5 < 13, no clamp.
        assert_eq!(world_select_scroll(0, 20, 20, false, true), (5, 1));
        // The C# quirk (:51021-51023): the guard reads PlayerList.Count - 7
        // but the clamp writes WorldList.Count - 7. With 20 worlds and only
        // 10 players: skip 5 + 5 = 10 >= 10 - 7 = 3 -> clamp to 20 - 7 = 13.
        assert_eq!(world_select_scroll(5, 20, 10, false, true), (13, 1));
        // Down-arrow at the last page (skip >= world_count - 7): not drawn.
        assert_eq!(world_select_scroll(13, 20, 20, false, true), (13, 0));
    }

    #[test]
    fn g22_the_world_select_rows_cue_one_arm_of_the_chain() {
        // The up tick (:51010) only fires while the arrow is drawn.
        assert_eq!(world_select_row_cue(0, false, 5, 20), Some(12));
        // At the top row 0 is the world row WorldList[0] (not an arrow since
        // menuSkip == 0), so the open arm (:51035) is the intended outcome.
        assert_eq!(world_select_row_cue(0, false, 0, 20), Some(10));
        // The down tick (:51019) only fires while more worlds follow.
        assert_eq!(world_select_row_cue(6, false, 0, 20), Some(12));
        assert_eq!(world_select_row_cue(6, false, 13, 20), Some(10));
        // Back row 7 (:51029) and the flag5 shortcut.
        assert_eq!(world_select_row_cue(7, false, 0, 20), Some(11));
        assert_eq!(world_select_row_cue(3, true, 0, 20), Some(11));
        // Open the world (:51035).
        assert_eq!(world_select_row_cue(3, false, 0, 20), Some(10));
        assert_eq!(world_select_row_cue(-1, false, 0, 20), None);
    }

    #[test]
    fn g22_the_delete_world_rows_erase_ten_and_back_eleven() {
        assert_eq!(delete_world_row_cue(1, false), Some(10)); // :51049
        assert_eq!(delete_world_row_cue(2, false), Some(11)); // :51054
        assert_eq!(delete_world_row_cue(0, true), Some(11)); // flag5 Back
        // The chain: the Erase row wins over the flag5 Back shortcut.
        assert_eq!(delete_world_row_cue(1, true), Some(10));
        assert_eq!(delete_world_row_cue(0, false), None); // the title row
    }

    #[test]
    fn g22_the_settings_forward_rows_cue_ten_and_volume_back_eleven() {
        // General/Interface/Video/Cursor/Keybindings/Language play 10.
        for row in [0, 1, 2, 4, 5, 6] {
            assert_eq!(settings_page_row_cue(row, false), [Some(10), None]);
        }
        // The Volume quirk (row 3) plays 11 (:51106), Back (row 7) 11 (:51135).
        assert_eq!(settings_page_row_cue(3, false), [Some(11), None]);
        assert_eq!(settings_page_row_cue(7, false), [None, Some(11)]);
        assert_eq!(settings_page_row_cue(8, false), [None, None]);
        // The hub's Back arm (:51132) is independent of the row arms: flag5
        // co-fires 11 after the row cue (and the Volume row plays 11 twice).
        assert_eq!(settings_page_row_cue(0, true), [Some(10), Some(11)]);
        assert_eq!(settings_page_row_cue(3, true), [Some(11), Some(11)]);
    }
}
