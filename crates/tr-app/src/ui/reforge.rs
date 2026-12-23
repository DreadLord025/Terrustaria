//! The reforge menu's draw block (`Main.DrawInventory`'s inline arm,
//! `Main.cs:42674-42773`, W4-g57): the (50, 270) context-5 input slot, the
//! `Lang.inter[46]` label + the coin breakdown, the (120, 310) hammer button
//! at `Main.reforgeScale` (`TextureAssets.Reforge[hover ? 1 : 0]`) and the
//! hovered button's `Lang.inter[19]` name. The hover-scale animation itself
//! runs in `App::update_reforge_menu` (`Main.cs:42650-42666`); this module
//! only draws. Visual only — no RNG.
//!
//! Documented skips (ANALYSIS, W4-g57): the button's
//! `UILinkPointNavigator.SetPosition` (`:42742`) is gamepad-only. The
//! piggy-bank/savings row (`ItemSlot.DrawSavings`, `:42731`) is drawn by the
//! CALLER, not here: `ui::draw`'s W4-d122 pass runs
//! `savings::draw_savings(..., 180.0, 258.0, horizontal: true)` —
//! `(num54 + 130, invBottom)` — inside the `reforgeItem.type > 0` arm
//! (`ui/mod.rs`, `Main.cs:42677`).

use glam::Vec2;
use tr_render::SpriteRenderer;

use super::{inventory, slot, text};
use crate::assets;
use crate::item::ItemSlot;

/// The block's literal anchors (`Main.cs:42674-42675`, `:42733-42734`) —
/// neither rides `Main.mH`.
const SLOT_X: f32 = 50.0;
const SLOT_Y: f32 = 270.0;
const BUTTON_CX: f32 = 120.0; // num62 = num54 + 70
const BUTTON_CY: f32 = 310.0; // num63 = num55 + 40
/// `Main.inventoryScale = 0.85` (set at `Main.cs:42103`, saved/restored at
/// `:42467`/`:42619` before the block).
const SCALE: f32 = 0.85;

/// `Colors.CoinPlatinum/Gold/Silver/Copper` (`ID/Colors.cs:31-37`).
const COIN_COLORS: [[u8; 4]; 4] = [
    [220, 220, 198, 255],
    [224, 201, 92, 255],
    [181, 192, 193, 255],
    [246, 138, 96, 255],
];

/// The coin breakdown (`Main.cs:42691-42730`): the floor-at-1 cost split
/// into platinum/gold/silver/copper counts (`:42691-42714`), each rendered
/// `[c/hex:count Lang.inter[15+i]] ` (`:42715-42730`). The hex is
/// `Colors.AlphaDarken(Coin*).Hex3()` — the coin colour ×
/// `mouseTextColor/255` (`ID/Colors.cs:122-125`), XNA byte truncation, lowercase
/// (`Utils.cs:2000-2003`'s `.ToLower()`).
pub(crate) fn coin_breakdown(cost: u64, mouse_text_color: u8) -> String {
    let mut num58 = (cost as i64).max(1); // `:42691-42695`
    let mut counts = [0i64; 4];
    for (i, unit) in [1_000_000i64, 10_000, 100, 1].iter().enumerate() {
        if num58 >= *unit {
            counts[i] = num58 / unit;
            num58 -= counts[i] * unit;
        }
    }
    let f = mouse_text_color as f32 / 255.0;
    let mut out = String::new();
    for i in 0..4 {
        if counts[i] > 0 {
            let c = super::color::mul(COIN_COLORS[i], f); // AlphaDarken
            out.push_str(&format!(
                "[c/{:02x}{:02x}{:02x}:{} {}] ",
                c[0],
                c[1],
                c[2],
                counts[i],
                crate::lang::inter(15 + i),
            ));
        }
    }
    out
}

/// The hovered button's name (`Main.cs:42745`: `Main.hoverItemName =
/// Lang.inter[19].Value`) — `Some` only while the button draws (the slot
/// holds an item) and the strict 30×30 hit box holds. The caller prints it
/// through the pending-mouse-text layer.
pub(crate) fn button_hover_name(slot: &ItemSlot, mouse: Vec2) -> Option<String> {
    (slot.kind > 0 && inventory::reforge_button_hit(mouse))
        .then(|| crate::lang::inter(19))
}

/// The `[c/hex:text]` snippet split (`ParseMessage`'s colour tags): the
/// visible chunks in order with their colour — the tag's `RRGGBB` with the
/// base alpha, or `base` for an untagged gap.
fn coded_chunks<'a>(s: &'a str, base: [f32; 4]) -> Vec<(&'a str, [f32; 4])> {
    let mut out = Vec::new();
    let mut rest = s;
    while !rest.is_empty() {
        let (chunk, color, next) = if let Some(tail) = rest.strip_prefix("[c/") {
            match tail.split_once(':') {
                Some((hex, after)) if hex.len() == 6 => {
                    let end = after.find(']').unwrap_or(after.len());
                    let rgb = |i: usize| {
                        u8::from_str_radix(&hex[i..i + 2], 16).unwrap_or(255) as f32 / 255.0
                    };
                    (
                        &after[..end],
                        [rgb(0), rgb(2), rgb(4), base[3]],
                        &after[(end + 1).min(after.len())..],
                    )
                }
                _ => (rest, base, ""),
            }
        } else {
            let end = rest.find("[c/").unwrap_or(rest.len());
            (&rest[..end], base, &rest[end..])
        };
        if !chunk.is_empty() {
            out.push((chunk, color));
        }
        rest = next;
    }
    out
}

/// The draw commands `draw_coded` emits, in the C# order
/// (`ChatManager.cs:351-353`): `LayoutSnippets` fixes every snippet's x
/// (`xs`), then `DrawColorCodedStringShadow` (`:202-208`) draws **all**
/// snippets for each of the four `ShadowDirections` × spread 2 (`:376-382`,
/// `:333`), and only then `DrawColorCodedString` (`:220-`) draws **all**
/// snippets' fills. The shadow colour is `baseColor.MultiplyRGBA(Color.Black)`
/// — black with the base alpha (`:337`). Each tuple is `(x, y, color,
/// chunk_index)`.
fn coded_draw_ops(
    chunks: &[(&str, [f32; 4])],
    xs: &[f32],
    y: f32,
    base_alpha: f32,
) -> Vec<(f32, f32, [f32; 4], usize)> {
    let mut ops = Vec::with_capacity(chunks.len() * 5);
    let shadow = [0.0, 0.0, 0.0, base_alpha];
    // `ShadowDirections` = {-UnitX, UnitX, -UnitY, UnitY} (`ChatManager.cs:376-382`).
    for (dx, dy) in [(-1.0f32, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
        for (i, &cx) in xs.iter().enumerate() {
            ops.push((cx + dx * 2.0, y + dy * 2.0, shadow, i));
        }
    }
    for (i, ((_, color), &cx)) in chunks.iter().zip(xs.iter()).enumerate() {
        ops.push((cx, y, *color, i));
    }
    ops
}

/// `ChatManager.DrawColorCodedStringWithShadow` (`ChatManager.cs:333-353`)
/// over the breakdown's `[c/HEX:text] ` snippets: `LayoutSnippets` lays the
/// chunks out left-to-right, then the four black-shadow copies (`spread = 2f`,
/// `ShadowDirections`, `:376-382`/`:200-204`) span ALL snippets, and the fill
/// pass (`:353`) paints every snippet in its own colour — the gaps in the
/// base colour. Unlike the earlier interleaved loop, no chunk's shadow can
/// land over the previous chunk's fill.
fn draw_coded(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    x: f32,
    y: f32,
    base: [f32; 4],
    s: &str,
) {
    let chunks = coded_chunks(s, base);
    let mut xs = Vec::with_capacity(chunks.len());
    let mut cx = x;
    for (chunk, _) in &chunks {
        xs.push(cx);
        cx += text::hud_text_width(r, lookups, chunk, 1.0);
    }
    for (px, py, color, i) in coded_draw_ops(&chunks, &xs, y, base[3]) {
        text::hud_text(r, lookups, px, py, 1.0, color, chunks[i].0);
    }
}

/// The label at `:42676`/`:42764`: `Lang.inter[46] + ": "` ("Reforge: ") while
/// the slot holds an item, the `Lang.inter[20]` empty-slot hint otherwise.
fn label_text(slot_item: &ItemSlot) -> String {
    if slot_item.kind > 0 {
        format!("{}: ", crate::lang::inter(46))
    } else {
        crate::lang::inter(20)
    }
}

/// The hammer button's draw rectangle (`:42733-42741`): `value4` centred on
/// `(120, 310)` with origin `Size() / 2f` at `Main.reforgeScale`.
fn button_rect(sheet_w: f32, sheet_h: f32, scale: f32) -> [f32; 4] {
    [
        BUTTON_CX - sheet_w * 0.5 * scale,
        BUTTON_CY - sheet_h * 0.5 * scale,
        sheet_w * scale,
        sheet_h * scale,
    ]
}

/// `TextureAssets.Reforge[hover ? 1 : 0]` (`:42736-42740`).
fn hover_sheet_index(mouse_reforge: bool) -> usize {
    usize::from(mouse_reforge)
}

/// The block itself (`Main.cs:42674-42773`). `reforge_scale` is
/// `Main.reforgeScale`, `mouse_reforge` the resolved hover latch
/// (`Main.cs:42735`'s `num64` — the port resolves it in
/// `App::update_reforge_menu` from the same hit box). `inv_back` is the
/// live `Main.inventoryBack` (the caller's `UiPulse::inventory_back`):
/// `ItemSlot.Draw` starts from it as `color2` (`ItemSlot.cs:2127`) and
/// context 5 takes no override, so the cell pulses 180…240 with the rest.
pub(crate) fn draw(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    slot_item: &ItemSlot,
    cost: u64,
    reforge_scale: f32,
    mouse_reforge: bool,
    mouse_text_color: u8,
    inv_back: [f32; 4],
    // a10-s04-2: the live HUD pulse. The context-5 slot's icon animates through
    // `ItemSlot.Draw` → `DrawItemIcon` in the C#, so it cannot ride a default
    // pulse (that pinned every animated icon to frame 0).
    pulse: super::UiPulse,
) {
    // `:42676` — `text = Lang.inter[46].Value + ": "` ("Reforge: ").
    let label = label_text(slot_item);
    if slot_item.kind > 0 {
        // `:42732` — the coin breakdown right of the label, white base.
        let breakdown = coin_breakdown(cost, mouse_text_color);
        let lx = SLOT_X + 50.0 + text::hud_text_width(r, lookups, &label, 1.0);
        draw_coded(r, lookups, lx, SLOT_Y, [1.0; 4], &breakdown);
        // `:42735-42742` — the hammer button: `[1]` while hovered, centred
        // on (120, 310) (origin `Size()/2`) at `Main.reforgeScale`.
        let sheet = lookups.ui_reforge[hover_sheet_index(mouse_reforge)];
        if let Some(sheet) = sheet {
            super::push_whole(
                r,
                lookups,
                &sheet,
                button_rect(sheet.width as f32, sheet.height as f32, reforge_scale),
                [1.0; 4],
            );
        }
    }
    // `:42766` — the label at (100, 270) in `Color(mouseTextColor ×4)`.
    let t = mouse_text_color as f32 / 255.0;
    draw_coded(r, lookups, SLOT_X + 50.0, SLOT_Y, [t, t, t, t], &label);
    // `:42773` — the context-5 slot (`Inventory_Back4`, `ItemSlot.cs:2222`).
    slot::draw_slot(
        r, lookups, slot_item, SLOT_X, SLOT_Y, 5, 0, false, SCALE, inv_back,
        super::UiPulse {
            text: mouse_text_color as f32 / 255.0,
            inventory_back: inv_back,
            ..pulse
        },
        None, -1, true, false,
    );
}

// --- witnesses (W4-g57) — WRITTEN NOT RUN (code-only swarm, no compiler) ---
#[cfg(test)]
mod tests {
    use super::*;

    /// `Main.cs:42691-42730`: 0 floors to 1 copper; the split walks
    /// platinum → gold → silver → copper; each row carries its coin colour
    /// (AlphaDarken at 255 = the raw colour) and the `Lang.inter[15+i]` row.
    #[test]
    fn the_coin_breakdown_matches_the_csharp_split() {
        let s = coin_breakdown(0, 255);
        assert!(s.starts_with("[c/f68a60:1 "), "0 floors to 1 copper: {s}");
        let s = coin_breakdown(1_234_567, 255);
        assert!(s.contains("[c/dcdcc6:1 "), "1 platinum: {s}");
        assert!(s.contains("[c/e0c95c:23 "), "23 gold: {s}");
        assert!(s.contains("[c/b5c0c1:45 "), "45 silver: {s}");
        assert!(s.contains("[c/f68a60:67 "), "67 copper: {s}");
        // The row order is platinum, gold, silver, copper (`:42715-42730`).
        let p = s.find("dcdcc6").unwrap();
        let g = s.find("e0c95c").unwrap();
        let si = s.find("b5c0c1").unwrap();
        let c = s.find("f68a60").unwrap();
        assert!(p < g && g < si && si < c);
        // A zero row prints nothing (`:42715`'s `> 0` gates).
        let s = coin_breakdown(100, 255);
        assert!(!s.contains("dcdcc6") && !s.contains("e0c95c"));
        assert!(s.contains("[c/b5c0c1:1 "));
    }

    /// `Colors.AlphaDarken` (`ID/Colors.cs:122-125`): ×190/255 truncates —
    /// copper (246,138,96) → (183,102,71).
    #[test]
    fn the_breakdown_darkens_by_the_mouse_text_clock() {
        let s = coin_breakdown(1, 190);
        assert!(s.starts_with("[c/b76647:1 "), "AlphaDarken at 190: {s}");
    }

    /// `Main.cs:42745`: the hover name is `Lang.inter[19]`, only with an
    /// item in the slot and the pointer strictly inside (105,135)×(295,325).
    #[test]
    fn the_hover_name_gates_on_the_item_and_the_strict_box() {
        let held = ItemSlot { kind: 1, name: "x", count: 1, prefix: 0 };
        assert!(button_hover_name(&held, Vec2::new(120.0, 310.0)).is_some());
        assert!(button_hover_name(&held, Vec2::new(105.0, 310.0)).is_none());
        assert!(button_hover_name(&held, Vec2::new(500.0, 500.0)).is_none());
        assert!(button_hover_name(&crate::item::EMPTY_SLOT, Vec2::new(120.0, 310.0)).is_none());
    }

    /// c2557 (`ChatManager.cs:351-353`): the coded breakdown parses into its
    /// `[c/hex:text]` chunks (plus base-coloured gaps), and the draw is two
    /// global passes — all four shadow directions over ALL chunks
    /// (`:202-208`, `ShadowDirections` `:376-382`), then all fills (`:353`):
    /// chunk 1's shadow never lands over chunk 0's fill.
    #[test]
    fn the_coded_breakdown_lays_out_chunks_and_draws_all_shadows_before_any_fill() {
        let base = [1.0; 4];
        let chunks = coded_chunks("[c/f68a60:1 Copper] ", base);
        assert_eq!(chunks.len(), 2, "copper chunk + trailing gap");
        assert_eq!(chunks[0].0, "1 Copper");
        assert_eq!(
            chunks[0].1,
            [0xf6u8 as f32 / 255.0, 0x8au8 as f32 / 255.0, 0x60u8 as f32 / 255.0, 1.0]
        );
        assert_eq!(chunks[1], (" ", base));
        // Two chunks at x = 10 / 20: ops are direction-major shadows, then fills.
        let two = [("a", [1.0, 0.0, 0.0, 1.0]), ("b", [0.0, 1.0, 0.0, 1.0])];
        let xs = [10.0, 20.0];
        let ops = coded_draw_ops(&two, &xs, 100.0, 1.0);
        assert_eq!(ops.len(), 10, "4 directions x 2 chunks + 2 fills");
        let order: Vec<usize> = ops.iter().map(|op| op.3).collect();
        assert_eq!(order, vec![0, 1, 0, 1, 0, 1, 0, 1, 0, 1]);
        let want_pos = [
            (8.0, 100.0),  // -UnitX: chunk 0, chunk 1
            (18.0, 100.0),
            (12.0, 100.0), // +UnitX
            (22.0, 100.0),
            (10.0, 98.0),  // -UnitY
            (20.0, 98.0),
            (10.0, 102.0), // +UnitY
            (20.0, 102.0),
        ];
        for (i, (px, py, col, _)) in ops[..8].iter().enumerate() {
            assert_eq!((*px, *py), want_pos[i], "shadow op {i}");
            assert_eq!(*col, [0.0, 0.0, 0.0, 1.0], "black with the base alpha");
        }
        assert_eq!(
            ops[8..].to_vec(),
            vec![(10.0, 100.0, two[0].1, 0), (20.0, 100.0, two[1].1, 1)],
            "fills come after every shadow"
        );
    }

    /// c22996 — `Main.cs:42676`/`:42764`: the label is `Lang.inter[46] + ": "`
    /// while the slot holds an item and the `Lang.inter[20]` empty-slot hint
    /// when it is empty (the draw's `reforgeItem.type > 0` branch).
    #[test]
    fn the_reforge_label_switches_on_the_slot_item() {
        crate::lang::init(tr_core::localization::GameCulture::English);
        let held = ItemSlot { kind: 1, name: "x", count: 1, prefix: 0 };
        let want_held = format!("{}: ", crate::lang::inter(46));
        assert_eq!(label_text(&held), want_held);
        assert_eq!(label_text(&crate::item::EMPTY_SLOT), crate::lang::inter(20));
        assert_ne!(label_text(&crate::item::EMPTY_SLOT), want_held);
    }

    /// c22996 — `Main.cs:42733-42741`: the hammer quad is centred on (120, 310)
    /// (`origin = value4.Size() / 2f`) and scaled by `Main.reforgeScale`; the
    /// hovered button selects `TextureAssets.Reforge[1]`, else `[0]`.
    #[test]
    fn the_hammer_button_rect_and_hover_sheet_follow_the_csharp() {
        assert_eq!(button_rect(30.0, 30.0, 1.0), [105.0, 295.0, 30.0, 30.0]);
        let quad = button_rect(30.0, 30.0, 0.85);
        assert!((quad[0] - (120.0 - 15.0 * 0.85)).abs() < 1e-5);
        assert!((quad[1] - (310.0 - 15.0 * 0.85)).abs() < 1e-5);
        assert!((quad[2] - 30.0 * 0.85).abs() < 1e-5);
        assert!((quad[3] - 30.0 * 0.85).abs() < 1e-5);
        assert_eq!(hover_sheet_index(false), 0);
        assert_eq!(hover_sheet_index(true), 1);
    }
}
