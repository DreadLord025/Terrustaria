//! The town-chatter UI half (S1-E-10b): the hover bubble
//! (`Main.DrawNPCChatBubble`, `Main.cs:44274-44300`) and the dialogue panel
//! (`NPCChatPanel.cs` - `Draw` `:52-86`, `DrawText` `:217-265`,
//! `DrawButtons` `:88-162`, `Close` `:267-271`).
//!
//! The selection ladder (`crate::npc_chat::get_chat`) and the right-click
//! open (`crate::world_sim::npcs::talk_to_npc`, `Main.cs:44208-44223`)
//! landed with S1-E-10a; this module draws their result.
//!
//! The interaction row is the full `NPCInteractions.All` registry
//! (`NPCInteractions.cs:487-532`): every conditioned entry (shops, Tax
//! Collector, Nurse, Close, OpenSign, `StardewValleyBit` (Give Cola) /
//! `DryadPurification` (Purify), Angler,
//! Pet, Old Man, Guide tip/reverse-craft, Party Girl, Tinkerer reforge,
//! Stylist, Dye Trader, Tavernkeep, Happiness, RequestHome) rides the same
//! [`live_interactions`] walk the draw and `app/clicks.rs` read.
//!
//! Still deferred (docs/ANALYSIS.md "Town chatter UI (S1-E-10b)"): the corner item
//! (`Main.DrawNPCChatBottomRightItem`, `:39789`), the gamepad/virtual-keyboard
//! arms, and the unported action bodies that currently only play their
//! sound/hop or clear the text (`Main.HelpText`, `Lang.BartenderHelpText`,
//! `NPC.SpawnSkeletron`). The sign-editing IME draw / panel anchor
//! (`NPCChatPanel.cs:242-255`) is ported: the caller feeds the platform
//! `IImeService.CompositionString` via `ime_composition` and receives the
//! `SetIMEPanelAnchor(vector2 + (0, 54), 0)` target via `ime_anchor`. The NPC portrait's Detailed arm landed with the
//! W4-g58 retire (`ui::chat_portrait`, the `:79` call site); its hop math
//! lives below (`portrait_hop_lift`).

use glam::Vec2;
use tr_render::SpriteRenderer;

use super::{text, text_wrap, UiPulse};
use crate::assets::Lookups;
use crate::npc::Npc;
use crate::npc_chat::{chat_box_height, chat_box_rect};

/// `TextDisplayCache.PrepareCache` (`TextDisplayCache.cs:19-30`):
/// `Utils.WordwrapString(text, FontAssets.MouseText.Value, 460, 10, …)`
/// (`Utils.cs:860-867`) — the ReLogic `WrappedTextBuilder` wrap at 460 px,
/// capped at 10 lines, ported 1:1 in `ui::text_wrap` (W4-d121, the
/// research/37 gap). The port measures with the retail `Mouse_Text` sheet
/// when loaded; the bitmap fallback estimates 8 px per char
/// (docs/ANALYSIS.md "Town chatter UI (S1-E-10b)"). The selection half's
/// `format_chat_lines` keeps its char-count wrap for the tests.
pub(crate) fn panel_lines(lookups: &Lookups, chat_text: &str) -> Vec<String> {
    const MAX_LINES: usize = 10; // `TextDisplayCache.cs:27`'s maxLines
    let max_w = crate::npc_chat::CHAT_TEXT_WRAP_WIDTH as f32;
    let (rows, line_amount) = text_wrap::wordwrap_string(
        lookups.ui_font.as_ref(),
        chat_text,
        max_w,
        MAX_LINES,
        crate::lang::active_culture(),
    );
    rows.into_iter().take(line_amount).flatten().collect()
}

/// `_neededInteractionLines = (int)Math.Ceiling(count / 4f)`
/// (`PrepareInteractions`, `NPCChatPanel.cs:174`,
/// `AllowedInteractionsPerLine = 4` `:30`) — the integer ceil the panel
/// height (`:68`) and the button-row origin (`:93`) both read. The
/// W4-d120 dynamic-lines fix (research/143 §1's 2-hunk patch, landed here
/// ahead of its publication — verified equivalent): the shop / happiness /
/// housing rows (g58/f38/d120's buttons) push the count past 4 at merge,
/// so the line count grows with the label list instead of pinning 1.
/// Zero interactions → 0 (`Ceiling(0f)`).
pub(crate) fn interaction_lines(count: usize) -> usize {
    count.div_ceil(4) // `Math.Ceiling(count / 4f)` (`:174`)
}

/// The live interaction list (`PrepareInteractions`, `NPCChatPanel.cs:
/// 164-175`): index 0 is always CloseChat, index 1 the sign's
/// Close/Edit-Save toggle while a sign is open. The labels ride
/// `Lang.inter[52]` (Close) and `Lang.inter[47]`/`[48]`
/// (`OpenSign.GetText`, `NPCInteractions.cs:22-29` — 47 while
/// `Main.editSign`, 48 otherwise).
pub(crate) fn interactions(sign_open: bool, edit_sign: bool) -> Vec<String> {
    let mut rows = vec![crate::lang::inter(52)];
    if sign_open {
        rows.push(crate::lang::inter(if edit_sign { 47 } else { 48 }));
    }
    rows
}

/// The Happiness button's label (`ReportHappiness.GetText`,
/// `NPCInteractions.cs:300-303`): `Language.GetTextValue("UI.NPCCheckHappiness")`.
pub(crate) fn happiness_label() -> String {
    crate::lang::text("UI.NPCCheckHappiness")
}

/// `PetAnimal.Condition` (`NPCInteractions.cs:153-158`):
/// `NPCID.Sets.IsTownPet[TalkNPCType]` — the talked-to NPC is one of the
/// eleven town pets (`NpcKind::is_town_pet`, `NPCID.cs:10118`).
pub(crate) fn is_town_pet_interaction(
    npcs: &[crate::npc::Npc],
    talk_npc: Option<usize>,
) -> bool {
    talk_npc.is_some_and(|i| npcs.get(i).is_some_and(|n| n.kind.is_town_pet()))
}

/// `PetAnimal.GetText` (`NPCInteractions.cs:160-163`):
/// `Language.GetTextValue("UI.PetTheAnimal")`.
pub(crate) fn pet_label() -> String {
    crate::lang::text("UI.PetTheAnimal")
}

/// `Main.IsItDay()` (`Main.cs:64539-64546`): a Remix world is always
/// "night" for `OldManCurse.Condition` (`NPCInteractions.cs:175-178`).
/// A08-0185.
pub(crate) fn is_it_day(world: &tr_core::world::World) -> bool {
    !world.seeds.contains(tr_core::seeds::SeedFlags::REMIX) && world.day_time
}

/// The per-frame inputs `PrepareInteractions`' Condition filter reads
/// (`NPCChatPanel.cs:164-175`, `NPCInteractions.cs:15-482`): the talk NPC
/// (`TalkNPCType`), the sign latch, the Dryad's Stardew gate, the town-pet /
/// happiness / homeless gates and the few world flags some buttons read.
#[derive(Clone, Copy)]
pub(crate) struct InteractionCtx {
    pub sign_open: bool,
    pub edit_sign: bool,
    pub talk_kind: Option<crate::npc::NpcKind>,
    pub talk_type: i32,
    pub stardew: bool,
    pub pet: bool,
    pub happiness: bool,
    pub can_show_homeless: bool,
    pub angler_quest_finished: bool,
    pub hard_mode: bool,
    pub is_day: bool,
    pub transformed_zoologist: bool,
    // A08-0152 — `NPCInteraction.TryAddCoins` (`NPCInteractions.cs:238-243`,
    // `:263-268`) reads the live purse, the latched happiness adjustment and
    // `Main.GetNurseHealCost()`.
    pub tax_money: i32,
    pub price_adjustment: f32,
    pub nurse_heal_cost: i32,
}

impl Default for InteractionCtx {
    fn default() -> Self {
        // `ShoppingSettings.NotInShop.PriceAdjustment = 1f` (`ShoppingSettings.cs:9-13`).
        Self {
            sign_open: false,
            edit_sign: false,
            talk_kind: None,
            talk_type: 0,
            stardew: false,
            pet: false,
            happiness: false,
            can_show_homeless: false,
            angler_quest_finished: false,
            hard_mode: false,
            is_day: false,
            transformed_zoologist: false,
            tax_money: 0,
            price_adjustment: 1.0,
            nurse_heal_cost: 0,
        }
    }
}

/// One `NPCInteraction` entry, in `NPCInteractions.Initialize` registration
/// order (`NPCInteractions.cs:487-532`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum NpcChatInteraction {
    OpenShop(u32),
    TaxCollectorCollectTaxes,
    NurseHeal,
    CloseChat,
    OpenSign,
    StardewValleyBit,
    DryadPurification,
    AnglerQuest,
    PetAnimal,
    OldManCurse,
    GuideTip,
    PartyGirlMusicSwap,
    GuideReverseCrafting,
    TinkererReforge,
    StylistHairWindow,
    DyeTraderRarePlant,
    TavernkeepAdvice,
    ReportHappiness,
    RequestHome,
}

/// The `OpenShop` registrations (`NPCInteractions.cs:489-513`):
/// `(TalkNPCType, shopIndex, customTextKey)`.
const SHOP_INTERACTIONS: &[(i32, u32, Option<&str>)] = &[
    (17, 1, None),
    (19, 2, None),
    (20, 3, None),
    (38, 4, None),
    (54, 5, None),
    (107, 6, None),
    (108, 7, None),
    (124, 8, None),
    (142, 9, None),
    (160, 10, None),
    (178, 11, None),
    (207, 12, None),
    (208, 13, None),
    (209, 14, None),
    (227, 15, None),
    (228, 16, None),
    (229, 17, None),
    (353, 18, None),
    (368, 19, None),
    (453, 20, None),
    (550, 21, None),
    (588, 22, None),
    (633, 23, None),
    (663, 24, None),
    (227, 25, Some("GameUI.PainterDecor")),
];

/// `PrepareInteractions` (`NPCChatPanel.cs:164-175`): walk
/// `NPCInteractions.All` in registration order and keep every entry whose
/// `Condition()` holds.
pub(crate) fn live_interactions(ctx: &InteractionCtx) -> Vec<NpcChatInteraction> {
    let mut out = Vec::new();
    for &(ty, shop, _) in SHOP_INTERACTIONS {
        if ctx.talk_type == ty {
            out.push(NpcChatInteraction::OpenShop(shop));
        }
    }
    // `NPCInteractions.cs:514-531` — the named actions in registration order.
    if ctx.talk_type == 441 {
        out.push(NpcChatInteraction::TaxCollectorCollectTaxes);
    }
    if ctx.talk_type == 18 {
        out.push(NpcChatInteraction::NurseHeal);
    }
    out.push(NpcChatInteraction::CloseChat); // `Condition() => true` (`:275`)
    if ctx.sign_open {
        out.push(NpcChatInteraction::OpenSign);
    }
    if ctx.talk_type == 20 && ctx.stardew {
        out.push(NpcChatInteraction::StardewValleyBit);
    }
    if ctx.talk_type == 20 && !ctx.stardew {
        out.push(NpcChatInteraction::DryadPurification);
    }
    if ctx.talk_type == 369 {
        out.push(NpcChatInteraction::AnglerQuest);
    }
    if ctx.pet {
        out.push(NpcChatInteraction::PetAnimal);
    }
    if ctx.talk_type == 37 && !ctx.is_day {
        out.push(NpcChatInteraction::OldManCurse);
    }
    if ctx.talk_type == 22 {
        out.push(NpcChatInteraction::GuideTip);
    }
    if ctx.talk_type == 208 {
        out.push(NpcChatInteraction::PartyGirlMusicSwap);
    }
    if ctx.talk_type == 22 {
        out.push(NpcChatInteraction::GuideReverseCrafting);
    }
    if ctx.talk_type == 107 {
        out.push(NpcChatInteraction::TinkererReforge);
    }
    if ctx.talk_type == 353 {
        out.push(NpcChatInteraction::StylistHairWindow);
    }
    if ctx.talk_type == 207 && ctx.hard_mode {
        out.push(NpcChatInteraction::DyeTraderRarePlant);
    }
    if ctx.talk_type == 550 {
        out.push(NpcChatInteraction::TavernkeepAdvice);
    }
    if ctx.happiness {
        out.push(NpcChatInteraction::ReportHappiness);
    }
    if ctx.can_show_homeless {
        out.push(NpcChatInteraction::RequestHome);
    }
    out
}

/// `NPCInteraction.GetText()` for one live entry (`NPCInteractions.cs`).
pub(crate) fn interaction_label(kind: NpcChatInteraction, edit_sign: bool) -> String {
    match kind {
        NpcChatInteraction::OpenShop(25) => crate::lang::text("GameUI.PainterDecor"),
        NpcChatInteraction::OpenShop(_) => crate::lang::inter(28),
        NpcChatInteraction::TaxCollectorCollectTaxes => crate::lang::inter(89),
        NpcChatInteraction::NurseHeal => crate::lang::inter(54),
        NpcChatInteraction::CloseChat => crate::lang::inter(52),
        NpcChatInteraction::OpenSign => crate::lang::inter(if edit_sign { 47 } else { 48 }),
        NpcChatInteraction::StardewValleyBit => crate::dryad_stardew::give_cola_button_text(),
        NpcChatInteraction::DryadPurification => crate::lang::inter(49),
        NpcChatInteraction::AnglerQuest => crate::lang::inter(64),
        NpcChatInteraction::PetAnimal => pet_label(),
        NpcChatInteraction::OldManCurse => crate::lang::inter(50),
        NpcChatInteraction::GuideTip => crate::lang::inter(51),
        NpcChatInteraction::PartyGirlMusicSwap => crate::lang::text("GameUI.Music"),
        NpcChatInteraction::GuideReverseCrafting => crate::lang::inter(25),
        NpcChatInteraction::TinkererReforge => crate::lang::inter(19),
        NpcChatInteraction::StylistHairWindow => crate::lang::text("GameUI.HairStyle"),
        NpcChatInteraction::DyeTraderRarePlant => crate::lang::inter(107),
        NpcChatInteraction::TavernkeepAdvice => crate::lang::text("UI.BartenderHelp"),
        NpcChatInteraction::ReportHappiness => happiness_label(),
        NpcChatInteraction::RequestHome => crate::lang::text("UI.NPCHousing"),
    }
}

/// `NPCInteraction.ShowExclamation` (`NPCInteraction.cs:7`): only
/// `StardewValleyBit` (`:81`), `AnglerQuest` (`:135`, while the day's quest
/// is open) and `RequestHome` (`:316`) raise the bubble.
pub(crate) fn interaction_show_exclamation(kind: NpcChatInteraction, ctx: &InteractionCtx) -> bool {
    match kind {
        NpcChatInteraction::StardewValleyBit | NpcChatInteraction::RequestHome => true,
        NpcChatInteraction::AnglerQuest => !ctx.angler_quest_finished,
        _ => false,
    }
}

/// The live interaction row with each entry's `ShowExclamation` flag.
fn interaction_row(ctx: &InteractionCtx) -> Vec<(String, bool)> {
    live_interactions(ctx)
        .into_iter()
        .map(|k| (interaction_label(k, ctx.edit_sign), interaction_show_exclamation(k, ctx)))
        .collect()
}

/// A08-0152 — `NPCInteraction.TryAddCoins` (`NPCInteractions.cs:238-243`,
/// `:263-268`): the coin total drawn beside the button; 0 for every other
/// interaction (the base `TryAddCoins` returns false).
pub(crate) fn coin_value_for(kind: NpcChatInteraction, ctx: &InteractionCtx) -> i32 {
    match kind {
        NpcChatInteraction::TaxCollectorCollectTaxes => {
            tax_collector_coin_value(ctx.tax_money, ctx.price_adjustment)
        }
        NpcChatInteraction::NurseHeal => nurse_coin_value(ctx.nurse_heal_cost),
        _ => 0,
    }
}

/// `Main.GetCoinValueText_TaxCollector`'s value (`Main.cs:41000-41006`):
/// `(int)((float)taxMoney / PriceAdjustment)`, clamped at 0.
pub(crate) fn tax_collector_coin_value(tax_money: i32, price_adjustment: f32) -> i32 {
    if price_adjustment <= 0.0 || !price_adjustment.is_finite() {
        return 0;
    }
    let v = (tax_money as f32 / price_adjustment) as i32;
    v.max(0)
}

/// `Main.GetCoinValueText_Nurse`'s clamp (`Main.cs:40929-40937`): the
/// positive-below-1 arm cannot fire for an `int`; a negative cost becomes 0.
pub(crate) fn nurse_coin_value(heal_cost: i32) -> i32 {
    heal_cost.max(0)
}

/// `GetCoinValueText_Nurse`/`GetCoinValueText_TaxCollector`'s tier repaint of
/// `chatColor` (`Main.cs:40973-40989`, `:41042-41058`): the highest non-zero
/// denomination picks the base RGB, each channel scaled by
/// `mouseTextColor / 255f` and truncated to a byte; A = `mouseTextColor`.
/// Only called for `coin_value > 0` (the `return coinValue > 0` flag).
pub(crate) fn coin_tier_color(coin_value: i32, mouse_text_color: i32) -> [f32; 4] {
    let (r, g, b) = if coin_value >= 1_000_000 {
        (220, 220, 198) // platinum (`num > 0`)
    } else if coin_value >= 10_000 {
        (224, 201, 92) // gold (`num2 > 0`)
    } else if coin_value >= 100 {
        (181, 192, 193) // silver (`num3 > 0`)
    } else {
        (246, 138, 96) // copper (`num4 > 0`)
    };
    let scale = mouse_text_color as f32 / 255.0;
    let ch = |c: i32| ((c as f32 * scale) as u8) as f32 / 255.0;
    [ch(r), ch(g), ch(b), scale]
}

/// The live `PrepareInteractions` count for a HUD caller that has the raw
/// world / NPC fields (the `ui::mod.rs` panel hit test): same ctx as the draw.
#[allow(clippy::too_many_arguments)]
pub(crate) fn hud_interaction_count(
    world: &tr_core::world::World,
    npcs: &[crate::npc::Npc],
    talk_npc: Option<usize>,
    sign_open: bool,
    edit_sign: bool,
    stardew: bool,
    happiness: bool,
) -> usize {
    let talk = talk_npc.and_then(|i| npcs.get(i));
    let ctx = InteractionCtx {
        sign_open,
        edit_sign,
        talk_kind: talk.map(|n| n.kind),
        talk_type: talk.map_or(0, |n| n.kind.cs_id() as i32),
        stardew,
        pet: is_town_pet_interaction(npcs, talk_npc),
        happiness,
        can_show_homeless: crate::happiness::can_show_homeless_text(talk),
        angler_quest_finished: world.angler_quest_finished,
        hard_mode: world.hard_mode,
        is_day: is_it_day(world), // A08-0185 `!Main.IsItDay()`
        transformed_zoologist: crate::happiness::should_bestiary_girl_be_lycantrope(
            world.blood_moon,
            world.day_time,
            world.moon_phase,
        ),
        tax_money: 0,
        price_adjustment: 1.0,
        nurse_heal_cost: 0,
    };
    live_interactions(&ctx).len()
}

/// `RequestHome.Interact`'s text half (`NPCInteractions.cs:328-369`):
/// `TownNPCMood_{Name}[Transformed].NoHome` (or the pet/slime chatter
/// category), a blank line, then `HousingText.HousingRequirements`
/// (`_Truffle` with `{NPCName}` = `talkNPC.FullName`, A08-0366).
/// `talk_full_name` is the talked NPC's `NPC.FullName` (`NPC.cs:6760-6770`);
/// `None` (no NPC in scope) falls back to the type name.
pub(crate) fn request_home_text(ctx: &InteractionCtx, talk_full_name: Option<&str>) -> String {
    let Some(kind) = ctx.talk_kind else {
        return String::new();
    };
    let net_id = kind.net_id();
    let mut category = crate::lang_tables::NPC_ID
        .iter()
        .find(|(id, _)| *id == kind.cs_id() as i32)
        .map(|(_, n)| format!("TownNPCMood_{n}"))
        .unwrap_or_default();
    if kind == crate::npc::NpcKind::Zoologist && ctx.transformed_zoologist {
        category.push_str("Transformed");
    }
    if net_id == 638 {
        category = "DogChatter".to_string();
    } else if net_id == 637 {
        category = "CatChatter".to_string();
    } else if net_id == 656 {
        category = "BunnyChatter".to_string();
    } else if crate::npc_ai_town::is_town_slime(net_id) {
        category = format!("Slime{}Chatter", crate::npc_chat::slime_chat_colour(kind.cs_id()));
    }
    let mut text = crate::lang::text(&format!("{category}.NoHome"));
    text.push_str("\n\n");
    if net_id == 160 {
        // A08-0366 / `NPCInteractions.cs:358-364`: `talkNPC.FullName` (the
        // given name through `Game.NPCTitle`, `NPC.cs:6760-6770`).
        let name = talk_full_name
            .map(str::to_string)
            .unwrap_or_else(|| crate::lang::npc_name(net_id));
        let subs = [("NPCName", tr_core::localization::Substitution::Text(name))];
        text.push_str(&crate::lang::text_format_with(
            "HousingText.HousingRequirements_Truffle",
            &subs,
        ));
    } else {
        text.push_str(&crate::lang::text("HousingText.HousingRequirements"));
    }
    text
}

/// The panel's box (`NPCChatPanel.cs:65-68` via the selection half's
/// `chat_box_rect`/`chat_box_height`): `[x, y, w, h]` in UI pixels.
/// `interaction_count` is the live label count ([`live_interactions`]) —
/// the height carries `ceil(count/4)` interaction lines (`:68`, `:174`).
pub(crate) fn panel_rect(
    lookups: &Lookups,
    screen: Vec2,
    chat_text: &str,
    interaction_count: usize,
) -> [f32; 4] {
    let lines = panel_lines(lookups, chat_text).len();
    panel_rect_for_lines(screen, lines, interaction_count)
}

/// [`panel_rect`] for an already-wrapped line count — the draw path computes
/// `panel_lines` once and reuses it for the box, the lines and the button
/// row, instead of re-wrapping `chat_text` per call (the C# caches the wrap
/// in `TextDisplayCache.PrepareCache`, `TextDisplayCache.cs:19-30`).
/// `pub(crate)` so the `ui::mod.rs` callers that sit outside the draw (the
/// portrait `TopLeft` and the `mouseInterface` panel hit test) can pass the
/// same count instead of wrapping the text a second and third time per frame.
pub(crate) fn panel_rect_for_lines(screen: Vec2, lines: usize, interaction_count: usize) -> [f32; 4] {
    let base = chat_box_rect(screen.x as i32, screen.y as i32);
    let h = chat_box_height(lines, interaction_lines(interaction_count));
    [base.x as f32, base.y as f32, base.w as f32, h as f32]
}

/// Whether the NPC/sign dialog panel is on screen and under the pointer —
/// the `LocalPlayer.mouseInterface = true` hit test (`NPCChatPanel.cs:66-68`,
/// `:81-84`). The panel only draws when `GUIChatDraw`'s gate passes
/// (`Main.cs:47949-47956`: `(npcChatText != "" || sign != -1) && !editChest`,
/// and not behind the in-game options window — the port's `ui/mod.rs` draw
/// gate) and `CanHoldConversation` holds (`NPCChatPanel.cs:278-285`:
/// `talkNPC >= 0 || sign != -1`). Shared by the `ui/mod.rs` sign-preview
/// suppression and the `clicks.rs` `mouse_interface_now` claim (A08-0001) so
/// the two cannot drift; `panel_rect` is the draw's own box (the interaction
/// buttons sit inside it).
#[allow(clippy::too_many_arguments)]
pub(crate) fn panel_claims_pointer(
    lookups: &Lookups,
    screen: Vec2,
    pointer: Vec2,
    chat_text: &str,
    world: &tr_core::world::World,
    npcs: &[crate::npc::Npc],
    talk_npc: Option<usize>,
    sign_open: bool,
    edit_sign: bool,
    stardew: bool,
    happiness: bool,
    chest_editing: bool,
    options_window_open: bool,
) -> bool {
    !options_window_open
        && (talk_npc.is_some() || sign_open)
        && (!chat_text.is_empty() || sign_open)
        && !chest_editing
        && crate::ui::in_rect(
            pointer,
            panel_rect(
                lookups,
                screen,
                chat_text,
                hud_interaction_count(
                    world,
                    npcs,
                    talk_npc,
                    sign_open,
                    edit_sign,
                    stardew,
                    happiness,
                ),
            ),
        )
}

/// The Close button's hit rect (`NPCChatPanel.cs:93-117`): the row origin
/// is `panelArea.BottomLeft() + (30, -22·lines + max(0, 2·(lines−1)) − 4)`,
/// the rect 22 tall and as wide as the label measured at scale 0.9
/// (shrunk to fit 260 px, `:113-117`). The Close-only convenience over
/// [`interaction_rects`] (one live interaction — the talk case); the
/// sign-aware sites pass the full row.
pub(crate) fn close_button_rect(lookups: &Lookups, screen: Vec2, chat_text: &str) -> [f32; 4] {
    interaction_rects(lookups, screen, chat_text, &[crate::lang::inter(52)])[0]
}

/// The full interaction row's rects (`DrawButtons`' per-button walk,
/// `NPCChatPanel.cs:93-135`): one rect per live label, the x advancing by
/// each measured width + 30 (`:135`), the `num % 4 == 0` row reset
/// (`:103-107`) which also steps y by `num / 4 * 22` (`:106` — the
/// W4-d120 compose note's y-step, landed with the dynamic line count).
/// The sign row joins while a sign is open ([`interactions`]).
pub(crate) fn interaction_rects(
    lookups: &Lookups,
    screen: Vec2,
    chat_text: &str,
    labels: &[String],
) -> Vec<[f32; 4]> {
    let panel = panel_rect(lookups, screen, chat_text, labels.len());
    interaction_rects_for_panel(lookups, panel, labels, &[])
}

/// [`interaction_rects`] with each entry's `TryAddCoins` total
/// (`NPCChatPanel.cs:110,140-144`, A08-0152): a button with `coins[i] > 0`
/// draws the coin row and shifts the next button by an extra 106 px.
pub(crate) fn interaction_rects_with_coins(
    lookups: &Lookups,
    screen: Vec2,
    chat_text: &str,
    labels: &[String],
    coins: &[i32],
) -> Vec<[f32; 4]> {
    let panel = panel_rect(lookups, screen, chat_text, labels.len());
    interaction_rects_for_panel(lookups, panel, labels, coins)
}

/// [`interaction_rects`] for a precomputed [`panel_rect`] box — the draw
/// path passes the panel it already laid out, so the text wraps once per
/// frame instead of twice.
fn interaction_rects_for_panel(
    lookups: &Lookups,
    panel: [f32; 4],
    labels: &[String],
    coins: &[i32],
) -> Vec<[f32; 4]> {
    let il = interaction_lines(labels.len()) as f32;
    let base_x = panel[0] + 30.0;
    let base_y = panel[1] + panel[3] - 22.0 * il + (2.0 * (il - 1.0)).max(0.0) - 4.0;
    let mut x = base_x;
    let mut y = base_y;
    let mut out = Vec::with_capacity(labels.len());
    for (i, label) in labels.iter().enumerate() {
        if i % 4 == 0 {
            x = base_x; // `:105`
            y = base_y + (i / 4) as f32 * 22.0; // `:106`
        }
        let w0 = text::ui_font_width(lookups, label, 0.9)
            .unwrap_or(label.chars().count() as f32 * 8.0 * 0.9);
        let shrink = if w0 > 260.0 { 260.0 / w0 } else { 1.0 };
        let w = (w0 * shrink).trunc(); // `:117`
        out.push([x, y, w, 22.0]);
        x += w + 30.0; // `:135`
        if coins.get(i).copied().unwrap_or(0) > 0 {
            x += 106.0; // `:140-144` — `rectangle.X += 106` after the coin row
        }
    }
    out
}

/// One crop of a sheet pushed at 1:1 — the panel's `ChatBack` splices draw
/// SOURCE rects (`NPCChatPanel.cs:71-72`), not stretched wholes.
fn push_crop(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    sheet: &tr_render::SheetRect,
    src: [f32; 4],
    dst: [f32; 4],
    tint: [f32; 4],
) {
    let (aw, ah) = (lookups.atlas_size.0 as f32, lookups.atlas_size.1 as f32);
    let uv = [
        (sheet.x as f32 + src[0]) / aw,
        (sheet.y as f32 + src[1]) / ah,
        (sheet.x as f32 + src[0] + src[2]) / aw,
        (sheet.y as f32 + src[1] + src[3]) / ah,
    ];
    r.push_ui_sprite([dst[0], dst[1]], [dst[2], dst[3]], uv, tint);
}

/// `Main.imeCompositionStringColor` (`Main.cs:1955`) = `ChatColors.ServerMessage`
/// (`ChatColors.cs:13`: `new Color(255, 240, 20)`, A = 255), drawn at
/// `NPCChatPanel.cs:252` through `DrawColorCodedStringWithShadow(..., string,
/// color)` (`ChatManager.cs:335-345`): the text and its `MultiplyRGBA(Black)`
/// shadow stay opaque, independent of the panel's `num` alpha. A08-0368.
pub(crate) fn ime_composition_color() -> [f32; 4] {
    let rgb = super::IME_COMPOSITION_STRING_COLOR;
    [
        rgb[0] as f32 / 255.0,
        rgb[1] as f32 / 255.0,
        rgb[2] as f32 / 255.0,
        1.0,
    ]
}

/// The shadow colour `DrawColorCodedStringShadow` hands every snippet's
/// `UniqueDraw` (`ChatManager.cs:251,337`): `baseColor.MultiplyRGBA(Color.Black)`
/// = `(0,0,0,num)`. XNA `Color.Black` is `(0,0,0,255)`, so glyph/item snippets
/// still draw in the four shadow passes while `num < 255` (`GlyphTagHandler.cs:
/// 123`, `ItemTagHandler.cs:42`); `None` is the `color == Color.Black` skip
/// (only when `mouseTextColor == 255`, so `num == 255`).
fn shadow_unique_color(num: i32) -> Option<[f32; 4]> {
    if num < 255 {
        Some([0.0, 0.0, 0.0, num as f32 / 255.0])
    } else {
        None
    }
}

/// `NPCChatPanel.Draw` (`NPCChatPanel.cs:52-86`) — the text-only port:
/// the two `ChatBack` splices at `Color(200,200,200,200)` (`:62`, `:71-72`),
/// the wrapped lines at `+(20,20)` stepping 30 px (`DrawText` `:217-235`)
/// in `Color(num,num,num,num)` with `num = (mouseTextColor·2 + 255)/3`
/// (`:63-64`), the sign-edit caret (`DrawText` `:236-262`, W4-f22) and the
/// interaction row (`DrawButtons` `:88-162` — Close plus the sign's
/// Edit/Save toggle). `sign_open`/`edit_sign` are `Player.sign >= 0` /
/// `Main.editSign`; `blinker` is the panel's own
/// `textBlinkerCount/State` (`:254-258`). Returns whether the pointer is
/// inside the panel — the C#'s `LocalPlayer.mouseInterface = true` arm
/// (`:81-84`); the port has no mouseInterface field yet, so the caller
/// records the flag (deferred).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_panel(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    screen: Vec2,
    chat_text: &str,
    pulse: UiPulse,
    mouse: Vec2,
    blinker: &mut super::chest::TextBlinker,
    ctx: &InteractionCtx,
    glyph_style: i32,
    ime_composition: &str,
    // `Main.SetIMEPanelAnchor` (`NPCChatPanel.cs:253`): the sign editor's
    // IME panel target `vector2 + (0, 54)` in panel/screen coordinates,
    // `None` while no composition is drawn.
    ime_anchor: &mut Option<(f32, f32)>,
) -> bool {
    *ime_anchor = None;
    let lines = panel_lines(lookups, chat_text);
    // `PrepareInteractions`' live count (`NPCChatPanel.cs:164-175`): every
    // conditioned `NPCInteractions.All` entry ([`live_interactions`]).
    let live = live_interactions(ctx).len();
    let panel = panel_rect_for_lines(screen, lines.len(), live);
    let (x, y, _w, h) = (panel[0], panel[1], panel[2], panel[3]);
    // `:71-72` — the top splice (source `(0, 0, ChatBack.Width(), h−30)`)
    // and the bottom 30 px (`(0, Height−30, Width, 30)`), both at scale 1:
    // the drawn width is the TEXTURE's width, not the 500 px box's.
    if let Some(sheet) = lookups.ui_chat_back {
        let tint = [200.0 / 255.0; 4];
        let sw = sheet.width as f32;
        let top_h = (h - 30.0).max(0.0);
        push_crop(r, lookups, &sheet, [0.0, 0.0, sw, top_h], [x, y, sw, top_h], tint);
        push_crop(
            r,
            lookups,
            &sheet,
            [0.0, sheet.height as f32 - 30.0, sw, 30.0],
            [x, y + h - 30.0, sw, 30.0],
            tint,
        );
    }
    // `DrawText` (`:215-235`): `allowRichText` is `talkNPC != -1` (`:38`) —
    // true while talking, false while a sign is open — so talk lines ride
    // `DrawColorCodedStringWithShadow` (`:228`; shadow
    // `baseColor.MultiplyRGBA(Color.Black)` = `(0,0,0,A)`, spread 2 —
    // `ChatManager.cs:335-345`) while sign lines ride `DrawBorderStringFourWay`
    // (`:234`; opaque `Color.Black`, `Utils.cs:2625-2657`). The sign case is
    // `sign_open`; the panel only draws without a sign while talking, so
    // `!sign_open` is the in-file twin of `allowRichText` (a `talk_npc` param
    // would touch the ui/mod.rs + frame/draw.rs callers).
    let m = (pulse.text * 255.0) as i32;
    let num = (m * 2 + 255) / 3; // `:63`
    let text_tint = [num as f32 / 255.0; 4];
    const SHADOW_RING: [[f32; 2]; 4] = [[2.0, 0.0], [-2.0, 0.0], [0.0, 2.0], [0.0, -2.0]];
    let talking = !ctx.sign_open;
    let alpha = num as f32 / 255.0;
    for (i, line) in lines.iter().enumerate() {
        let lx = x + 20.0;
        let ly = y + 20.0 + i as f32 * 30.0;
        // `:228` fades the shadow with the text alpha; `:234` keeps it opaque.
        if talking {
            // `ChatManager.DrawColorCodedStringWithShadow` (`:335-355`,
            // `:241-246`): parse the line into `TextSnippet`s (colour `[c/..]`,
            // `[a:..]`, item `[i:..]`, glyph `[g:..]`), draw the four shadow
            // passes in `baseColor.MultiplyRGBA(Color.Black)` = `(0,0,0,A)`
            // spread 2, then each snippet in its own colour.
            let spans = crate::chat::parse_message(line, [num as u8; 3]);
            for [dx, dy] in SHADOW_RING {
                let mut sx = lx;
                for span in &spans {
                    match span.kind {
                        crate::chat::ChatSnippetKind::Glyph { index, style } => {
                            // C0990: `GlyphSnippet.UniqueDraw` draws the shadow
                            // silhouette in `color = (0,0,0,num)` when
                            // `num < 255` (`GlyphTagHandler.cs:123-141`).
                            if let Some(sc) = shadow_unique_color(num) {
                                super::draw_chat_glyph(
                                    r,
                                    lookups,
                                    index,
                                    style,
                                    sx + dx,
                                    ly + dy,
                                    1.0,
                                    glyph_style,
                                    pulse.global_time,
                                    sc,
                                );
                            }
                            sx += 26.0;
                        }
                        crate::chat::ChatSnippetKind::Item => {
                            // `ItemSnippet.UniqueDraw` ignores `color` for the
                            // icon (`Color.White`) but still draws it in every
                            // shadow pass while `color != Color.Black`
                            // (`ItemTagHandler.cs:42-47`).
                            if shadow_unique_color(num).is_some() {
                                super::draw_chat_item_icon(
                                    r,
                                    lookups,
                                    span,
                                    sx + dx,
                                    ly + dy,
                                    1.0,
                                    pulse,
                                );
                            }
                            sx += 24.0;
                        }
                        _ => {
                            sx += text::hud_text_run(
                                r,
                                lookups,
                                sx + dx,
                                ly + dy,
                                1.0,
                                [0.0, 0.0, 0.0, alpha],
                                &span.text,
                            );
                        }
                    }
                }
            }
            let mut sx = lx;
            for span in &spans {
                match span.kind {
                    crate::chat::ChatSnippetKind::Glyph { index, style } => {
                        // A08-0117 / `GlyphSnippet.UniqueDraw` (`GlyphTagHandler.cs:120-145`):
                        // the fill pass's `GetVisibleColor` is
                        // `ChatManager.WaveColor(Color.White)` (`GlyphSnippet` sets
                        // `Color = Color.White`, `:73`; `TextSnippet.cs:47`), i.e.
                        // `Main.mouseTextColor` wave over white. (C0990: the shadow
                        // pass above draws its own `(0,0,0,num)` silhouette.)
                        let gc = super::chat_wave_color([255, 255, 255], m.clamp(0, 255) as u8);
                        super::draw_chat_glyph(
                            r,
                            lookups,
                            index,
                            style,
                            sx,
                            ly,
                            1.0,
                            glyph_style,
                            pulse.global_time,
                            gc,
                        );
                        sx += 26.0;
                        continue;
                    }
                    crate::chat::ChatSnippetKind::Item => {
                        super::draw_chat_item_icon(r, lookups, span, sx, ly, 1.0, pulse);
                        sx += 24.0;
                        continue;
                    }
                    _ => {}
                }
                // A08-0367 — `ConvertNormalSnippets` + `PlainSnippet.GetVisibleColor`
                // (`PlainTagHandler.cs:20-23`): a `[c/HEX:…]` snippet keeps its own
                // opaque `Color(r,g,b)` (A = 255, `ColorTagHandler.cs:16`); the
                // plain/name runs keep the panel's `num` alpha.
                let span_alpha = if span.has_opaque_color() { 1.0 } else { alpha };
                let c = [
                    span.color[0] as f32 / 255.0,
                    span.color[1] as f32 / 255.0,
                    span.color[2] as f32 / 255.0,
                    span_alpha,
                ];
                sx += text::hud_text_run(r, lookups, sx, ly, 1.0, c, &span.text);
            }
        } else {
            text::draw_border_string(
                r,
                lookups,
                text::BorderFont::Ui,
                lx,
                ly,
                1.0,
                &SHADOW_RING,
                text_tint,
                line,
            );
        }
    }
    // The sign-edit caret (`DrawText` `:236-264`, W4-f22 + the IME half):
    // only while `Main.editSign` and the last line exists; the x rides the
    // last line's measured width, the composition string (`:244-255`) draws
    // in `imeCompositionStringColor` at the measured caret x (wrapping to
    // `amountOfLines * 30` past 460 px) and advances the caret x by its
    // width, the blinker is `++count >= 20` toggle (`:256-260` — the same
    // 20-frame half-period as the chest editor's), the "|" draws at state 1
    // (`:261-264`). The platform `IImeService.CompositionString` feed is the
    // caller's `ime_composition` (`ChatMonitor::ime_composition`, fed by
    // winit `Ime::Preedit`/`Commit` in `app/loop.rs`); the `:253` anchor
    // `vector2 + (0, 54)` is returned through `ime_anchor` for the window
    // layer's `set_ime_cursor_area`.
    if ctx.edit_sign && !lines.is_empty() {
        let last = &lines[lines.len() - 1];
        let last_w = text::ui_font_width(lookups, last, 1.0)
            .unwrap_or(last.chars().count() as f32 * 8.0);
        let mut cx = x + 20.0 + last_w;
        let mut cy = y + 20.0 + (lines.len() - 1) as f32 * 30.0;
        if !ime_composition.is_empty() {
            let cw = text::ui_font_width(lookups, ime_composition, 1.0)
                .unwrap_or(ime_composition.chars().count() as f32 * 8.0);
            // `:248` — `if (x + vector2.X - vector.X > 460f) vector2 =
            // vector + new Vector2(0f, amountOfLines * 30)`.
            if last_w + cw > 460.0 {
                cx = x + 20.0;
                cy = y + 20.0 + lines.len() as f32 * 30.0;
            }
            // `:253` — `SetIMEPanelAnchor(vector2 + new Vector2(0f, 54f), 0f)`:
            // the composition origin (post-wrap, pre-advance) offset 54 px down.
            *ime_anchor = Some((cx, cy + 54.0));
            // A08-0368 — `:252` draws the composition with
            // `DrawColorCodedStringWithShadow(..., Main.imeCompositionStringColor)`:
            // opaque text and opaque `MultiplyRGBA(Black)` shadow, independent of
            // the panel's `num` alpha ([`ime_composition_color`]).
            let ime_color = ime_composition_color();
            text::draw_border_string_faded(
                r,
                lookups,
                text::BorderFont::Ui,
                cx,
                cy,
                1.0,
                &SHADOW_RING,
                ime_color,
                ime_composition,
            );
            cx += cw;
        }
        blinker.advance();
        if blinker.on {
            // `:263` draws the caret with `DrawColorCodedStringWithShadow`
            // regardless of `allowRichText` — the faded shadow.
            text::draw_border_string_faded(
                r,
                lookups,
                text::BorderFont::Ui,
                cx,
                cy,
                1.0,
                &SHADOW_RING,
                text_tint,
                "|",
            );
        }
    }
    draw_interactions(r, lookups, panel, pulse, mouse, ctx);
    super::in_rect(mouse, panel)
}

/// The interaction row (`DrawButtons`, `NPCChatPanel.cs:88-162`): every
/// live label at its [`interaction_rects`] rect — idle scale 0.9 / hover
/// 1.2 (`:96`, `:119`), the label colour `(b, b/1.1, b/2, b)` (`:102`),
/// the shadow Black idle / Brown hovered (`:121`), the origin
/// `(0, stringSize.Y·0.5)` at the rect's left/centre-Y (`:120-122`) with
/// the hover x-shift `−(1.2−0.9)·width·0.5` (`:125`).
#[allow(clippy::too_many_arguments)]
fn draw_interactions(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    panel: [f32; 4],
    pulse: UiPulse,
    mouse: Vec2,
    ctx: &InteractionCtx,
) {
    // W4-f30 + W4-f22 union: ONE interaction row. `NPCChatPanel.
    // PrepareInteractions` (`:164-175`) preserves `NPCInteractions.All`'s
    // registration order (shops, TaxCollector, Nurse, Close, OpenSign,
    // `StardewValleyBit` (Give Cola) / `DryadPurification`, Angler, Pet, OldMan, Guide, PartyGirl, ...,
    // ReportHappiness, RequestHome). `DrawButtons` (`:98-156`) walks that
    // list left-to-right; [`interaction_row`] is the same walk.
    let row = interaction_row(ctx);
    let labels: Vec<String> = row.iter().map(|(label, _)| label.clone()).collect();
    // A08-0152 — `TryAddCoins(ref chatColor, out coinValue)` (`:110`).
    let coins: Vec<i32> = live_interactions(ctx)
        .iter()
        .map(|k| coin_value_for(*k, ctx))
        .collect();
    let rects = interaction_rects_for_panel(lookups, panel, &labels, &coins);
    for (((label, show_exclamation), rect), coin_value) in
        row.iter().zip(rects.iter()).zip(coins.iter())
    {
        draw_interaction(r, lookups, *rect, label, pulse, mouse, *show_exclamation, *coin_value);
        if *coin_value > 0 {
            // `NPCChatPanel.cs:140-144`: `ItemSlot.DrawMoney(..., rectangle.X - 45,
            // rectangle.Y - 44, Utils.CoinsSplit(coinValue), horizontal: true)`.
            draw_coin_row(r, lookups, *rect, *coin_value);
        }
    }
}

/// `NPCChatPanel.DrawButtons`' coin row (`NPCChatPanel.cs:140-144`) via
/// `ItemSlot.DrawMoney` (`ItemSlot.cs:3677-3710`, `fromSavings: false`): the
/// static frame-0 coin (kind `74 - i`, platinum first) with the count text
/// clamped at 999, scale 0.75, drawn after the button; `rect` is the button's
/// own rect (`rectangle.X` before `+= Width + 30`). A08-0152.
fn draw_coin_row(r: &mut SpriteRenderer, lookups: &Lookups, rect: [f32; 4], coin_value: i32) {
    let shopx = rect[0] + rect[2] + 30.0 - 45.0; // `rectangle.X - 45` (`:142`) after `:135`
    let shopy = rect[1] - 44.0;
    let coins = super::savings::coins_split(i64::from(coin_value));
    let ls = lookups.item_font.as_ref().map(|f| f.line_spacing).unwrap_or(8.0);
    for i in 0..4 {
        let raw = coins[3 - i]; // `:3696` — platinum first
        let num = raw.min(999); // `:3697-3700`
        let (cx, cy) = (shopx + 24.0 * i as f32 + 45.0, shopy + 50.0); // `:3705`
        super::coin_slot::draw_item_coin(
            r,
            lookups,
            (cx, cy),
            3 - i,
            0,
            1.0,
            1024.0,
            [1.0; 4],
            1.0,
        ); // `:3706`
        let (tx, ty) =
            super::savings::money_text_pos(true, i, raw, shopx, shopy, cx, cy, ls, 0.75);
        text::draw_border_string(
            r,
            lookups,
            text::BorderFont::Item,
            tx,
            ty,
            0.75,
            &[[-2.0, 0.0], [2.0, 0.0], [0.0, -2.0], [0.0, 2.0]],
            [1.0; 4],
            &num.to_string(),
        ); // `:3707`
    }
}

/// `DrawButtons`' exclamation-icon position (`NPCChatPanel.cs:136-139`):
/// `vector3 + new Vector2(stringSize.X * num4, 0f) + new Vector2(8f, 0f)`.
/// `vector3` is the (hover-shifted) text origin `px`, `stringSize` is the 0.9
/// measurement (`w0`) scaled by `1.2/0.9` while hovered (`:126`), `num4` is
/// `shrink`, and the y is `rectangle.Center.Y` (`rect[1] + 11`).
fn exclamation_icon_pos(rect: [f32; 4], px: f32, w0: f32, shrink: f32, hovered: bool) -> [f32; 2] {
    let hover_scale = if hovered { 1.2 / 0.9 } else { 1.0 };
    [px + w0 * hover_scale * shrink + 8.0, rect[1] + rect[3] * 0.5]
}

/// `Utils.DrawNotificationIcon` (`Utils.cs:442-461`): the `UI_quickicon1`
/// bubble — its rotation sways `sin(GlobalTimeWrappedHourly % 2 / 2 * 2π) *
/// 2π * 0.035`, its alpha lerps White ↔ White/2 by `sin(2π * (t % 1)) * 0.5
/// + 0.5`, origin `(w/2, h - 4)`, scale 1. Same maths as
/// `map_npc_icons::draw_notification_icon` (private there).
fn draw_notification_icon(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    pos: [f32; 2],
    global_time: f32,
    rotation_multiplier: f32,
) {
    let Some(sheet) = lookups.ui_quickicon1 else {
        return;
    };
    let Some(uv) = lookups.hud_uv(Some(&sheet)) else {
        return;
    };
    let (w, h) = (sheet.width as f32, sheet.height as f32);
    let amount = (std::f32::consts::TAU * (global_time % 1.0)).sin() * 0.5 + 0.5;
    let rot = (global_time % 2.0 / 2.0 * std::f32::consts::TAU).sin()
        * std::f32::consts::TAU
        * 0.035
        * rotation_multiplier;
    // `Color.Lerp(color, value2, amount)` with `value2.A /= 2`: rgb stays 1,
    // alpha lerps 1 → 0.5 (the byte `/2` is 127/255).
    let a = 1.0 + (127.0 / 255.0 - 1.0) * amount;
    let tint = [1.0, 1.0, 1.0, a];
    let (s, c) = rot.sin_cos();
    let (ox, oy) = (w * 0.5, h - 4.0);
    let tl = [pos[0] - (ox * c - oy * s), pos[1] - (ox * s + oy * c)];
    r.push_ui_sprite_rot(tl, [w, h], uv, tint, rot);
}

/// One interaction button (`DrawButtons`, `NPCChatPanel.cs:88-162`): idle
/// scale 0.9 / hover 1.2 (`:96`, `:119`), the label colour
/// `(b, b/1.1, b/2, b)` (`:102`), the shadow Black idle / Brown hovered
/// (`:121`), the origin `(0, stringSize.Y·0.5)` at the rect's
/// left/centre-Y (`:120-122`) with the hover x-shift
/// `−(1.2−0.9)·width·0.5` (`:125`).
/// One interaction button's draw — the `DrawButtons` loop body (f22).
/// `show_exclamation` is `NPCInteraction.ShowExclamation`
/// (`NPCInteraction.cs:7`): the Stardew bit's tinted bubble draws at
/// `vector3 + (stringSize.X·num4, 0) + (8, 0)` (`:136-139`).
#[allow(clippy::too_many_arguments)]
fn draw_interaction(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    rect: [f32; 4],
    label: &str,
    pulse: UiPulse,
    mouse: Vec2,
    show_exclamation: bool,
    coins: i32,
) {
    let hovered = super::in_rect(mouse, rect);
    let b = (pulse.text * 255.0) as i32;
    let mut chat_color = [
        b as f32 / 255.0,
        (b as f64 / 1.1) as i32 as f32 / 255.0, // `:102` — `(int)(b/1.1)`
        (b / 2) as f32 / 255.0,
        b as f32 / 255.0,
    ];
    if coins > 0 {
        // A08-0152 / `NPCChatPanel.cs:110` — `TryAddCoins(ref chatColor, ...)`
        // repaints the label in the coin tier colour
        // (`Main.cs:40973-40989`, `:41042-41058`).
        chat_color = coin_tier_color(coins, b);
    }
    // `Color.Brown` = (165, 42, 42) — the hovered shadow (`:121`).
    let shadow = if hovered {
        [165.0 / 255.0, 42.0 / 255.0, 42.0 / 255.0, 1.0]
    } else {
        [0.0, 0.0, 0.0, 1.0]
    };
    let scale = if hovered { 1.2 } else { 0.9 };
    let w0 = text::ui_font_width(lookups, label, 0.9).unwrap_or(label.chars().count() as f32 * 8.0 * 0.9);
    let shrink = if w0 > 260.0 { 260.0 / w0 } else { 1.0 };
    let mut px = rect[0];
    if hovered {
        // `:125` — `(int)((1.2 − 0.9) · rectangle.Width · 0.5)`.
        px -= ((1.2 - 0.9) * rect[2] * 0.5).floor();
    }
    // `origin = (0, stringSize.Y · 0.5)` (`:120`) where stringSize is
    // `ChatManager.GetStringSize` at scale 0.9 (`:112`), i.e.
    // `MeasureString(label).Y * 0.9` with the glyph `Padding.Height` floor
    // (`DynamicSpriteFont.cs:311`, A08-0390); XNA applies origin × draw scale,
    // so the top-left y is centre-Y − h(0.9)·0.5·(scale·shrink).
    let lh = text::ui_font_text_height(lookups, label, 0.9).unwrap_or(8.0 * 0.9);
    let py = rect[1] + rect[3] * 0.5 - lh * 0.5 * scale * shrink;
    // `ChatManager.DrawColorCodedStringShadow` (`:132`): four passes at
    // `ShadowDirections · spread` — ±X/±Y × 2 (`ChatManager.cs:200-205`,
    // `:376-382`) — in Brown hovered / Black idle (`:121`), then the
    // colour pass (`DrawColorCodedString`, `:133`).
    for [dx, dy] in [[2.0, 0.0], [-2.0, 0.0], [0.0, 2.0], [0.0, -2.0]] {
        text::draw_border_string(
            r,
            lookups,
            text::BorderFont::Ui,
            px + dx,
            py + dy,
            scale * shrink,
            &[],
            shadow,
            label,
        );
    }
    text::draw_border_string(
        r,
        lookups,
        text::BorderFont::Ui,
        px,
        py,
        scale * shrink,
        &[],
        chat_color,
        label,
    );
    if show_exclamation {
        // `NPCChatPanel.cs:136-139`: `if (interaction.ShowExclamation)
        // Utils.DrawNotificationIcon(spriteBatch, vector3 + new
        // Vector2(stringSize.X * num4, 0f) + new Vector2(8f, 0f), 0f);`
        let pos = exclamation_icon_pos(rect, px, w0, shrink, hovered);
        // `NPCChatPanel.cs:138` passes rotationMultiplier `0f`, so the bubble
        // stays upright and only its alpha pulses (`Utils.cs:450`).
        draw_notification_icon(r, lookups, pos, pulse.global_time, 0.0);
    }
}

/// `Utils.EaseOutBounce` (`Utils.cs:355-358`) → `BounceEaseOut(x, 4, 2.0)`
/// (`:360-363`): `1 − (1−t)² · |sin(t·4π)|` — the portrait hop's landing
/// curve. f64 throughout (the C# is `double`).
pub(crate) fn ease_out_bounce(x: f64) -> f64 {
    1.0 - (1.0 - x).powi(2) * (x * (4.0 * std::f64::consts::PI)).sin().abs()
}

/// `Main.DrawNPCPortrait`'s hop lift (`Main.cs:41388-41431`): the frame
/// counter's `num3 = num % 120`, `num4 = num / 120` (`:41411-41412`);
/// while `num4 == 0` (`:41415`) the portrait centre lifts by `(-56) * 0.25
/// * (1 − EaseOutBounce(clamp(num3, 0, 80) / 80))` px (`:41429-41430` —
/// `num2 = 56` `:41406`, the negative y is UP). Past frame 119 the lift is
/// 0 and stays 0 (the `num4 == 0` gate — the hop does NOT repeat every
/// 120 frames). The C# `if (0 != 0)` wobble (`:41417-41424`) and
/// `flag2 = false` sway (`:41432-41444`) are dead code — dropped. The
/// portrait DRAW itself is deferred (no portrait system, S1-E-10b); this
/// is the animation state the draw will consume.
pub(crate) fn portrait_hop_lift(frame_counter: i32) -> f32 {
    let num3 = (frame_counter % 120) as f64;
    let num4 = frame_counter / 120;
    if num4 != 0 {
        return 0.0;
    }
    let t = num3.clamp(0.0, 80.0) / 80.0;
    (-56.0f64 * 0.25 * (1.0 - ease_out_bounce(t))) as f32
}

/// `Main.DoNPCPortraitHop` (`Main.cs:41755-41758`): the counter resets to
/// 0 — the next drawn frame starts the hop. Called by the talk open
/// (`Player.SetTalkNPC`, `Player.cs:4383-4391` — the `NPCPortraits` lookup
/// gates it; every ported town kind has a portrait row, `NPCID.cs:5894+`)
/// and the chat actions (`ReportHappiness.Interact` `NPCInteractions.cs:
/// 310`, the nurse/tax/angler/guide/dryad/party-girl/tavernkeep texts).
pub(crate) fn do_npc_portrait_hop(app: &mut crate::app::App) {
    app.npc_chat_portrait_frame_counter = 0;
}

/// `Main.cs:44184` — `nPC.townNPC || type == 105/106/123/354/376/579/453/589`:
/// the bubble/talk town set (same members as `world_sim::npcs::talk_to_npc`;
/// A08-0153). Type 453 is the Skeleton Merchant, already in
/// `is_town_npc_like`.
fn is_chat_bubble_town(kind: crate::npc::NpcKind) -> bool {
    kind.is_town_npc_like()
        || matches!(
            kind,
            crate::npc::NpcKind::BoundGoblin
                | crate::npc::NpcKind::BoundWizard
                | crate::npc::NpcKind::BoundMechanic
                | crate::npc::NpcKind::WebbedStylist
                | crate::npc::NpcKind::SleepingAngler
                | crate::npc::NpcKind::BartenderUnconscious
                | crate::npc::NpcKind::SleepingGolfer
        )
}

/// The hover pick behind `Main.instance.currentNPCShowingChatBubble`
/// (`Main.cs:44208`, set in `HoverOverNPCs` `:44124-44253`): walk the NPCs
/// in slot order and skip inactive / shimmer-transparent ones (`:44131`, so
/// a shimmered town NPC gets no bubble) and the `:44153` type filter
/// (`world_hover::npc_hover_excluded`). The C# hover box is the feet-anchored
/// frame rect (`:44138-44150`, `world_hover::npc_hover_rect_with_lookups`
/// with its 87-92 / 677 / 695-696 overrides). The first hovered NPC that
/// passes the filter ends the walk (`:44242`/`:44244-44248`) — critters,
/// non-town NPCs and town NPCs outside the reach region (`:44186-44190`)
/// stop the scan instead of letting a later NPC win. Its bubble shows only
/// when it is town-like, its box intersects the player's
/// `TileReachCheckSettings.Simple` world region (`:44127`) and the
/// projectile-651 / stinky / mouseInterface gates (`:44192-44203`) are
/// clear, while the player lives. Type 685 (`:44155-44180`) has no bubble
/// branch and does not break the walk.
pub(crate) fn bubble_npc(
    npcs: &[Npc],
    player: Option<&crate::player::Player>,
    lookups: &Lookups,
    mouse_world: Vec2,
    mouse_interface: bool,
) -> Option<usize> {
    let p = player?;
    if p.hp <= 0 {
        return None;
    }
    // The same ±5/±3-tile region the talk arm reads
    // (`world_sim::npcs::chat_world_region`, `TileReachCheckSettings.cs:76-89`).
    let (lx, ly, hx, hy) = crate::world_sim::npcs::chat_world_region(p);
    // `Main.cs:44192-44203`: projectile 651 / stinky / mouseInterface clear the bubble.
    let gates_clear = !p.luck_state.stinky
        && p.owned_projectile_counts.get(651).copied().unwrap_or(0) == 0
        && !mouse_interface;
    for (i, n) in npcs.iter().enumerate() {
        if n.hp <= 0 || n.shimmer_transparency > 0.0 {
            continue; // `:44131` — `!active || CurrentlyShimmerTransparent()`
        }
        if super::world_hover::npc_hover_excluded(n) {
            continue; // `:44153` — the buried-mimic / 694 / 690 / 488 filter
        }
        let owned = n.offset_clone(); // `:44137` — `position += netOffset`
        let r = super::world_hover::npc_hover_rect_with_lookups(&owned, lookups);
        let hovered = mouse_world.x >= r[0]
            && mouse_world.x < r[0] + r[2]
            && mouse_world.y >= r[1]
            && mouse_world.y < r[1] + r[3];
        if !hovered {
            continue;
        }
        if n.kind.net_id() == 685 {
            continue; // `:44155-44180`: no bubble branch and no break
        }
        let bubble = gates_clear
            && is_chat_bubble_town(n.kind)
            && {
                let (w, h) = n.size();
                n.x < hx && n.x + w > lx && n.y < hy && n.y + h > ly
            };
        // `:44244-44248`: the first hovered NPC ends the walk either way.
        return if bubble { Some(i) } else { None };
    }
    None
}

/// `Main.DrawNPCChatBubble` (`Main.cs:44274-44300`), drawn from
/// `DrawInterface_1_1_DrawEmoteBubblesInWorld` (`:47693-47703`) under the
/// world→UI zoom transform — the same `(world − camera)·zoom + screen/2`
/// the emote bubbles ride (`ui::emotes::draw`).
///
/// `num = −(width/2 + 8)` (`:44276`, integer division), flipping to
/// `+(width/2 + 8)` with `SpriteEffects.FlipHorizontally` when
/// `spriteDirection == −1` (`:44283-44287`); the y is
/// `npc.y − Chat.Height()` (`:44277`), −18 more for the cat's ai[0]==5
/// sit (`:44278-44281`, type 637 — no port kind yet, the check rides the
/// net id). The gravity-flip arm (`:44288-44292`, A08-0154) mirrors the Y
/// about `screenHeight` and adds `FlipVertically` when `player.gravDir != 1f`.
/// The tint is `Color(mouseTextColor ×4)` (`:44297`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_bubble(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    npcs: &[Npc],
    player: Option<&crate::player::Player>,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    mouse: Vec2,
    pulse: UiPulse,
    mouse_interface: bool,
) {
    let Some(sheet) = lookups.ui_chat_bubble else {
        return;
    };
    // The UI pointer back into world pixels (the inverse of the emote
    // transform) — `Main.mouseX/Y` under the zoom matrix.
    let mouse_world = Vec2::new(
        (mouse.x - screen.x * 0.5) / zoom + camera.x,
        (mouse.y - screen.y * 0.5) / zoom + camera.y,
    );
    let Some(i) = bubble_npc(npcs, player, lookups, mouse_world, mouse_interface) else {
        return;
    };
    let n = &npcs[i];
    let (w, _h) = n.size();
    let half_w = (w as i32) / 2; // `:44276`'s integer `width / 2`
    let chat_w = sheet.width as f32;
    let chat_h = sheet.height as f32;
    let mut num = -(half_w + 8);
    let mut y_world = n.y - chat_h;
    if n.kind.net_id() == 637 && n.ai[0] == 5.0 {
        y_world -= 18.0; // `:44278-44281`
    }
    let flip = n.sprite_dir == -1;
    if flip {
        num = half_w + 8; // `:44286`
    }
    // `:44288-44292` — `player[myPlayer].gravDir != 1f`: FlipVertically and
    // `num2 = screenHeight - num2 - TextureAssets.Chat.Height()`.
    let reverse_gravity = player.is_some_and(|p| p.grav_dir != 1.0);
    // `:44293` — `(float)(TextureAssets.Chat.Width() / 2)`, integer division.
    let x_world = n.x + half_w as f32 - (sheet.width / 2) as f32 - num as f32;
    let mut pos = [
        (x_world - camera.x) * zoom + screen.x * 0.5,
        (y_world - camera.y) * zoom + screen.y * 0.5,
    ];
    if reverse_gravity {
        pos[1] = bubble_y_mirrored(pos[1], screen.y, chat_h, zoom);
    }
    let (aw, ah) = (lookups.atlas_size.0 as f32, lookups.atlas_size.1 as f32);
    let mut uv = [
        sheet.x as f32 / aw,
        sheet.y as f32 / ah,
        (sheet.x + sheet.width) as f32 / aw,
        (sheet.y + sheet.height) as f32 / ah,
    ];
    if flip {
        uv = crate::render::player_layers::flip_uv(uv, true);
    }
    if reverse_gravity {
        uv = crate::render::player_layers::flip_uv_v(uv, true);
    }
    let m = pulse.text;
    r.push_ui_sprite(pos, [chat_w * zoom, chat_h * zoom], uv, [m; 4]);
}

/// `DrawNPCChatBubble`'s reverse-gravity Y (`Main.cs:44288-44292`):
/// `num2 = screenHeight - num2 - TextureAssets.Chat.Height()` in pre-zoom
/// screen space. The port's output `(y_world − camera)·zoom + screen/2` is a
/// centred scale about `screen/2`, so the mirrored output is
/// `screen_h − chat_h·zoom − y`. A08-0154.
pub(crate) fn bubble_y_mirrored(y: f32, screen_h: f32, chat_h: f32, zoom: f32) -> f32 {
    screen_h - chat_h * zoom - y
}

/// `Main.DrawInterface_19_SignTileBubble` (`Main.cs:46965-46988`, the
/// layer at `:45970` — `InterfaceScaleType.Game`, the world zoom
/// matrix): the placed-sign bubble while `Main.signBubble` holds.
/// `num/num2` are the int-truncated anchor
/// `(int)(signX/signY − screenPosition.X/Y)` (`:46969-46970`) passed through
/// the Game-scale zoom matrix `Translate(−translation)·Scale(zoom)`
/// (`GameInterfaceLayer.cs:23-27`, `SpriteViewMatrix.cs:149-154`); the port's
/// `camera` is the view centre, so `screenPosition = camera − screen/2`
/// (A08-0370, [`sign_bubble_anchor`]). The sign sits RIGHT of the player
/// (`signX > position.X + width`, `:46976`) flips the sheet horizontally
/// and shifts `−8 − Chat2.Width()` (`:46979`); otherwise `+8` (`:46983`).
/// The draw is at `(num, num2 − 22)` in `Color(mouseTextColor ×4)`
/// (`:46985-46986`). The `gravDir == −1` mirror (`:46971-46974`, A08-0155)
/// replaces `num2` with `screenHeight − num2 − 32` before the zoom matrix.
/// W4-f22.
pub(crate) fn draw_sign_bubble(
    r: &mut SpriteRenderer,
    lookups: &Lookups,
    player: Option<&crate::player::Player>,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    anchor: Option<(i32, i32)>,
    pulse: UiPulse,
) {
    let Some((sx, sy)) = anchor else {
        return; // `if (Main.signBubble)` (`:46967`)
    };
    let Some(sheet) = lookups.ui_sign_bubble else {
        return;
    };
    let Some(p) = player else {
        return;
    };
    // `:46969-46970` — `(int)(signX - screenPosition.X)` truncates BEFORE the
    // Game-scale zoom matrix (`GameInterfaceLayer.cs:23-27`); `screenPosition`
    // is the view's top-left (`camera − screen/2` in the port's centre form).
    // A08-0370.
    let screen_pos = camera - screen * 0.5;
    let [mut num, mut num2] = sign_bubble_anchor(
        screen_pos,
        screen,
        zoom,
        sx,
        sy,
        p.grav_dir == -1.0,
    );
    let flip = sx as f32 > p.x + p.width; // `:46976`
    if flip {
        num += (-8.0 - sheet.width as f32) * zoom; // `:46979`
    } else {
        num += 8.0 * zoom; // `:46983`
    }
    let (aw, ah) = (lookups.atlas_size.0 as f32, lookups.atlas_size.1 as f32);
    let mut uv = [
        sheet.x as f32 / aw,
        sheet.y as f32 / ah,
        (sheet.x + sheet.width) as f32 / aw,
        (sheet.y + sheet.height) as f32 / ah,
    ];
    if flip {
        uv = crate::render::player_layers::flip_uv(uv, true);
    }
    let m = pulse.text;
    r.push_ui_sprite(
        [num, num2 - 22.0 * zoom], // `:46985`
        [sheet.width as f32 * zoom, sheet.height as f32 * zoom],
        uv,
        [m; 4],
    );
}

/// `DrawInterface_19_SignTileBubble`'s anchor in window pixels
/// (`Main.cs:46969-46974`): `num = ((int)(signX − screenPosition.X) −
/// translation.X)·zoom` (`:46969-46970`) and `num2` likewise, both under the
/// Game-scale zoom matrix `Translate(−translation)·Scale(zoom)`
/// (`GameInterfaceLayer.cs:23-27`) with `translation = round(screen/2 −
/// screen/(2·zoom))` (`SpriteViewMatrix.cs:149-154`, banker's rounding). With
/// `gravDir == −1` (`:46971-46974`) the pre-zoom Y is replaced by
/// `screenHeight − (int)(signY − screenPosition.Y) − 32`. A08-0370 / A08-0155.
pub(crate) fn sign_bubble_anchor(
    screen_pos: Vec2,
    screen: Vec2,
    zoom: f32,
    sx: i32,
    sy: i32,
    reverse_gravity: bool,
) -> [f32; 2] {
    let dx = (sx as f32 - screen_pos.x) as i32 as f32;
    let dy = (sy as f32 - screen_pos.y) as i32 as f32;
    let translation = Vec2::new(
        (screen.x * 0.5 - screen.x * 0.5 / zoom).round_ties_even(),
        (screen.y * 0.5 - screen.y * 0.5 / zoom).round_ties_even(),
    );
    let y_pre = if reverse_gravity {
        screen.y - dy - 32.0
    } else {
        dy
    };
    [
        (dx - translation.x) * zoom,
        (y_pre - translation.y) * zoom,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets;

    /// The live button rect for `kind` over the app's current talk state —
    /// the same `InteractionCtx` `app/clicks.rs` builds.
    fn live_button_rect(
        app: &crate::app::App,
        screen: Vec2,
        kind: NpcChatInteraction,
    ) -> Option<[f32; 4]> {
        let talk = app.talk_npc.and_then(|i| app.npcs.get(i));
        let ctx = InteractionCtx {
            sign_open: app.player.as_ref().is_some_and(|p| p.sign >= 0),
            edit_sign: app.sign_editing(),
            talk_kind: talk.map(|n| n.kind),
            talk_type: talk.map_or(0, |n| n.kind.cs_id() as i32),
            stardew: crate::dryad_stardew::can_dryad_play_stardew_animation_slot(
                app.inventory.get(app.selected),
                talk,
            ),
            pet: is_town_pet_interaction(&app.npcs, app.talk_npc),
            happiness: !crate::happiness::can_show_homeless_text(talk)
                && !app.shopping_settings.happiness_report.is_empty(),
            can_show_homeless: crate::happiness::can_show_homeless_text(talk),
            angler_quest_finished: app.world.angler_quest_finished,
            hard_mode: app.world.hard_mode,
            is_day: app.world.day_time,
            transformed_zoologist: crate::happiness::should_bestiary_girl_be_lycantrope(
                app.world.blood_moon,
                app.world.day_time,
                app.world.moon_phase,
            ),
            tax_money: app.world.tax_money,
            price_adjustment: app.shopping_settings.price_adjustment,
            nurse_heal_cost: app.nurse_heal_cost(),
        };
        let kinds = live_interactions(&ctx);
        let labels: Vec<String> = kinds
            .iter()
            .map(|k| interaction_label(*k, ctx.edit_sign))
            .collect();
        let coins: Vec<i32> = kinds.iter().map(|k| coin_value_for(*k, &ctx)).collect();
        let i = kinds.iter().position(|k| *k == kind)?;
        interaction_rects_with_coins(&app.lookups, screen, &app.npc_chat_text, &labels, &coins)
            .get(i)
            .copied()
    }

    /// `NPCChatPanel.cs:65-68` + `:93` — with one interaction line the
    /// panel is `30 + 30·lines + 30` tall and the Close row sits at
    /// `bottom − 22 − 4`, 30 px in from the left edge.
    #[test]
    fn the_close_row_rides_the_panel_bottom() {
        let lookups = assets::Lookups::default();
        let screen = Vec2::new(1920.0, 1080.0);
        let panel = panel_rect(&lookups, screen, "Hello there", 1);
        // One text line (no font sheet: the 8 px/char estimate keeps
        // "Hello there" well under 460), one interaction line.
        assert_eq!(panel, [710.0, 100.0, 500.0, 90.0], "30 + 30·1 + 30·1");
        let rect = close_button_rect(&lookups, screen, "Hello there");
        assert_eq!(rect[0], 740.0, "panel left + 30 (`:93`)");
        assert_eq!(rect[1], 100.0 + 90.0 - 22.0 - 4.0, "bottom − 22·1 − 4 (`:93`)");
        assert_eq!(rect[3], 22.0, "the 22 px row (`:97`)");
    }

    /// `TextDisplayCache.cs:27` — `Utils.WordwrapString(text, …, 460, 10)`
    /// caps the display at 10 lines; explicit newlines break rows.
    #[test]
    fn the_text_cache_caps_at_ten_lines() {
        let lookups = assets::Lookups::default();
        let many = "line\n".repeat(30);
        assert_eq!(panel_lines(&lookups, &many).len(), 10);
        assert_eq!(
            panel_lines(&lookups, "one\ntwo"),
            vec!["one".to_string(), "two".to_string()]
        );
    }

    /// `Main.cs:44127`/`:44204` — the bubble pick needs a live town-like
    /// NPC under BOTH the pointer and the player's reach region.
    #[test]
    fn the_bubble_pick_gates_on_hover_and_reach() {
        let lookups = assets::Lookups::default();
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.player = Some(crate::player::Player::spawn(&app.world));
        let p = app.player.as_ref().unwrap();
        let mut guide = Npc::new(crate::npc::NpcKind::Guide, p.x + 16.0, p.y, 1, 0.0);
        guide.hp = guide.max_hp;
        let (gw, gh) = guide.size();
        let over = Vec2::new(guide.x + gw * 0.5, guide.y + gh * 0.5);
        let npcs = vec![guide];
        assert_eq!(
            bubble_npc(&npcs, app.player.as_ref(), &lookups, over, false),
            Some(0)
        );
        // Off the NPC box: no bubble.
        assert_eq!(
            bubble_npc(
                &npcs,
                app.player.as_ref(),
                &lookups,
                over + Vec2::new(500.0, 0.0),
                false,
            ),
            None
        );
        // Out of reach (the region is ±5 tiles): no bubble even hovered.
        let mut far = npcs.clone();
        far[0].x += 16.0 * 40.0;
        let far_over = Vec2::new(far[0].x + gw * 0.5, far[0].y + gh * 0.5);
        assert_eq!(
            bubble_npc(&far, app.player.as_ref(), &lookups, far_over, false),
            None
        );
        // c22962/c22963: projectile 651 / stinky / mouseInterface clear the
        // bubble (`Main.cs:44192-44203`).
        let mut loud = app.player.take().unwrap();
        loud.owned_projectile_counts[651] = 1;
        assert_eq!(bubble_npc(&npcs, Some(&loud), &lookups, over, false), None);
        loud.owned_projectile_counts[651] = 0;
        loud.luck_state.stinky = true;
        assert_eq!(bubble_npc(&npcs, Some(&loud), &lookups, over, false), None);
        loud.luck_state.stinky = false;
        assert_eq!(bubble_npc(&npcs, Some(&loud), &lookups, over, true), None);
        app.player = Some(loud);
        // c22965: a shimmer-transparent NPC is skipped (`:44131`).
        let mut shimmered = npcs.clone();
        shimmered[0].shimmer_transparency = 0.89;
        assert_eq!(
            bubble_npc(&shimmered, app.player.as_ref(), &lookups, over, false),
            None
        );
        // c22967: the first hovered NPC ends the walk — a critter in front of
        // the Guide blocks the bubble (`:44244-44248`).
        let mut critter = Npc::new(crate::npc::NpcKind::Bunny, npcs[0].x, npcs[0].y, 1, 0.0);
        critter.hp = critter.max_hp;
        let (cw, ch) = critter.size();
        let c_over = Vec2::new(critter.x + cw * 0.5, critter.y + ch * 0.5);
        let stacked = vec![critter, npcs[0].clone()];
        assert_eq!(
            bubble_npc(&stacked, app.player.as_ref(), &lookups, c_over, false),
            None
        );
    }

    /// `CloseChat.Interact` → `Main.CloseNPCChatOrSign`
    /// (`NPCInteractions.cs:283-286`, `Main.cs:41760-41772`): the click
    /// clears `talkNPC`/`npcChatText` and plays sound 11; the panel's
    /// `Close` resets `_lastHovered` (`NPCChatPanel.cs:265-269`).
    #[test]
    fn the_close_button_click_clears_the_talk_state() {
        // The `LegacyInterface.52` label the button measures/prints — the
        // same guard the language readers hold (npc_chat.rs's init_lang).
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.talk_npc = Some(0);
        app.npc_chat_text = "Hello there".to_string();
        let (sw, sh) = app.screen_size();
        let rect = close_button_rect(&app.lookups, Vec2::new(sw, sh), &app.npc_chat_text);
        app.mouse_pos = Vec2::new(rect[0] + 2.0, rect[1] + 2.0);
        app.ui_left_press = true;
        app.handle_npc_chat_clicks();
        assert_eq!(app.talk_npc, None, "SetTalkNPC(-1) (`Main.cs:41763`)");
        assert!(app.npc_chat_text.is_empty(), "npcChatText = \"\" (`:41765`)");
        assert!(!app.ui_left_press, "the press is consumed (`NPCChatPanel.cs:152`)");
        // `Close()` reset `_lastHovered = -1` inside `Interact`, then the
        // `DrawButtons` tail re-latched the hovered row (`:157-161`); the next
        // Draw's `CanHoldConversation` false arm calls `Close()` again (`:54-57`).
        app.handle_npc_chat_clicks();
        assert_eq!(app.npc_chat_last_hovered, -1, "Close resets _lastHovered (`:267`)");
    }

    /// `NPCInteractions.Initialize` + `DrawButtons` (`NPCInteractions.cs:518`,
    /// `NPCChatPanel.cs:135`): the Dryad is a shop NPC (`Shop(20, 3)`) before
    /// Close; with the Stardew bit the Give Cola button (`StardewValleyBit`,
    /// `NPCInteractions.cs:79-103`, label `StardewTalk.GiveColaButtonText`
    /// `:92-95`) follows Close at Close's width + 30. The complementary
    /// `DryadPurification` button (`:105-131`, `Lang.inter[49]`, registered
    /// `:519`) holds when the bit does not.
    #[test]
    fn the_give_cola_button_follows_close_in_the_button_rects_helper() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let lookups = assets::Lookups::default();
        let screen = Vec2::new(1920.0, 1080.0);
        let dryad = crate::npc::NpcKind::Dryad;
        // No Stardew bit: no Give Cola button; DryadPurification shows instead.
        let no = interaction_row(&InteractionCtx {
            talk_kind: Some(dryad),
            talk_type: 20,
            ..Default::default()
        });
        assert!(
            !no.iter()
                .any(|(l, _)| *l == crate::dryad_stardew::give_cola_button_text()),
            "no Give Cola (StardewValleyBit) without the Stardew bit"
        );
        assert!(
            no.iter().any(|(l, _)| *l == crate::lang::inter(49)),
            "DryadPurification without the Stardew bit (`NPCInteractions.cs:105-131`)"
        );
        // The Dryad's Stardew row: Close stays first of the named actions,
        // the Give Cola (`StardewValleyBit`) button follows at Close's right
        // edge + 30 (`:135`).
        let ctx = InteractionCtx {
            talk_kind: Some(dryad),
            talk_type: 20,
            stardew: true,
            ..Default::default()
        };
        let row = interaction_row(&ctx);
        let labels: Vec<String> = row.iter().map(|(l, _)| l.clone()).collect();
        let rects = interaction_rects(&lookups, screen, "Hello there", &labels);
        let close_i = labels.iter().position(|l| *l == crate::lang::inter(52)).unwrap();
        let cola_i = labels
            .iter()
            .position(|l| *l == crate::dryad_stardew::give_cola_button_text())
            .unwrap();
        assert_eq!(cola_i, close_i + 1, "StardewValleyBit follows Close");
        let close = rects[close_i];
        let cola = rects[cola_i];
        assert_eq!(cola[0], close[0] + close[2] + 30.0, "`:135`");
        assert_eq!(cola[1], close[1]);
        assert_eq!(cola[3], 22.0);
        assert!(cola[2] > 0.0);
    }

    /// c2550 (`NPCChatPanel.cs:136-139`, `NPCInteractions.cs:81`,
    /// `NPCInteraction.cs:7`): among the ported interaction buttons only
    /// `StardewValleyBit` has `ShowExclamation => true`; its icon lands at
    /// `vector3 + (stringSize.X·num4, 0) + (8, 0)` with `stringSize` scaled by
    /// `1.2/0.9` on hover (`:126`) and the y at `rectangle.Center.Y`.
    #[test]
    fn the_stardew_button_is_the_only_exclamation_and_its_icon_rides_the_hover_scale() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        // Flags: Shop, Close, Stardew, Pet, Happiness — only Stardew is flagged.
        let ctx = InteractionCtx {
            talk_kind: Some(crate::npc::NpcKind::Dryad),
            talk_type: 20,
            stardew: true,
            pet: true,
            happiness: true,
            ..Default::default()
        };
        let row = interaction_row(&ctx);
        assert_eq!(row.len(), 5, "Shop, Close, Stardew, Pet, Happiness");
        assert_eq!(
            row.iter().map(|(_, e)| *e).collect::<Vec<_>>(),
            vec![false, false, true, false, false]
        );
        let plain = interaction_row(&InteractionCtx {
            sign_open: true,
            edit_sign: true,
            ..Default::default()
        });
        assert!(plain.iter().all(|(_, e)| !*e), "sign row has no exclamation");
        // Icon anchor: rect (100, 200, 72, 22), w0 = 72 at 0.9, shrink 1.
        let rect = [100.0, 200.0, 72.0, 22.0];
        let idle = exclamation_icon_pos(rect, 100.0, 72.0, 1.0, false);
        assert!((idle[0] - 180.0).abs() < 1e-3, "100 + 72 + 8: {idle:?}");
        assert_eq!(idle[1], 211.0, "rectangle.Center.Y");
        // Hovered: px = 100 − floor(0.3·72·0.5) = 90; stringSize grows
        // 1.2/0.9 → 72·(4/3) = 96 → 90 + 96 + 8 = 194.
        let hov = exclamation_icon_pos(rect, 90.0, 72.0, 1.0, true);
        assert!((hov[0] - 194.0).abs() < 1e-3, "{hov:?}");
        assert_eq!(hov[1], 211.0);
        // Shrink: w0 = 468 > 260 → shrink = 260/468 → rectangle.Width = 260.
        let shrink = 260.0 / 468.0;
        let wide = [100.0, 200.0, 260.0, 22.0];
        let idle = exclamation_icon_pos(wide, 100.0, 468.0, shrink, false);
        assert!((idle[0] - 368.0).abs() < 1e-3, "100 + 260 + 8: {idle:?}");
        // Hover: px = 100 − floor(0.3·260·0.5) = 61;
        // stringSize·num4 = 468·(1.2/0.9)·(260/468) = 346.6667.
        let hov = exclamation_icon_pos(wide, 61.0, 468.0, shrink, true);
        let want = 61.0 + 468.0 * (1.2 / 0.9) * shrink + 8.0;
        assert!((hov[0] - want).abs() < 1e-3, "{hov:?} vs {want}");
        assert_eq!(hov[1], 211.0);
    }

    /// W4-f22 — the sign interaction row (`NPCInteractions.cs:15-42`,
    /// registered after CloseChat at `:515-516`): with a sign open the row
    /// carries Close + Edit (inter 48) / Save (inter 47 while editing), the
    /// second rect rides the first's width + 30 (`NPCChatPanel.cs:135`),
    /// and the Edit click opens the ctx-1 keyboard while the Save click
    /// submits (`OpenSign.Interact`, `:31-41`).
    #[test]
    fn the_sign_row_toggles_edit_and_save() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        // A sign record + the open latch (the OpenSign state).
        app.world.signs.push(Some(tr_core::wld::sections::WldSign {
            text: "stored".into(),
            x: 2,
            y: 2,
        }));
        // `Sign.TextSign` (`Sign.cs:29-38`) only writes when the record's tile
        // is a live sign (`Main.tileSign`); otherwise it KillSigns. Give the
        // record its tile (55 = Sign) so the submit exercises the write arm.
        if let Some(t) = app.world.tile_mut(2, 2) {
            t.kind = 55;
            t.flags |= tr_core::tile::FLAG_ACTIVE;
        }
        app.player = Some(crate::player::Player::spawn(&app.world));
        if let Some(p) = app.player.as_mut() {
            p.sign = 0;
        }
        app.npc_chat_text = "stored".into();
        let labels = interactions(true, false);
        assert_eq!(labels.len(), 2, "Close + Edit");
        assert_eq!(labels[0], crate::lang::inter(52));
        assert_eq!(labels[1], crate::lang::inter(48));
        assert_eq!(interactions(true, true)[1], crate::lang::inter(47), "Save while editing");
        assert_eq!(interactions(false, false).len(), 1, "no sign, no row");
        let (sw, sh) = app.screen_size();
        let screen = Vec2::new(sw, sh);
        let rects = interaction_rects(&app.lookups, screen, &app.npc_chat_text, &labels);
        assert_eq!(rects[1][0], rects[0][0] + rects[0][2] + 30.0, "`:135`");
        // The Edit click opens the keyboard (`OpenSign.Interact`'s else).
        app.mouse_pos = Vec2::new(rects[1][0] + 2.0, rects[1][1] + 2.0);
        app.ui_left_press = true;
        app.handle_npc_chat_clicks();
        assert!(app.sign_editing(), "OpenVirtualKeyboard(1) ran");
        assert!(!app.ui_left_press, "the press is consumed");
        // The Save click submits the live text and closes the editor.
        if let Some(crate::app::flow::FrontScreen::Keyboard(s)) = app.front.as_mut() {
            s.state.text = "written".into();
        }
        let labels = interactions(true, true);
        let rects = interaction_rects(&app.lookups, screen, "written", &labels);
        app.mouse_pos = Vec2::new(rects[1][0] + 2.0, rects[1][1] + 2.0);
        app.ui_left_press = true;
        app.handle_npc_chat_clicks();
        assert!(!app.sign_editing(), "SubmitSignText closed the editor");
        assert_eq!(
            tr_core::wld::sections::signs::get(&app.world.signs, 0)
                .expect("slot 0")
                .text,
            "written"
        );
        assert_eq!(app.player.as_ref().unwrap().sign, 0, "the sign stays open");
    }

    /// W4-f22 retire — the d120 compose note's dynamic-lines fix:
    /// `_neededInteractionLines = ceil(count/4)` (`NPCChatPanel.cs:174`)
    /// grows the panel (`:68`'s `30·lines + max(0, 2·(lines−1))`) and the
    /// `num % 4 == 0` reset steps the row y by `num / 4 * 22` (`:106`).
    /// With 5 buttons the 5th rides a second row 22 px down at the row
    /// origin; the ≤4 rows keep the landed one-line layout.
    #[test]
    fn more_than_four_buttons_wrap_to_a_second_row() {
        let lookups = assets::Lookups::default();
        let screen = Vec2::new(1920.0, 1080.0);
        assert_eq!(interaction_lines(0), 0, "ceil(0/4)");
        assert_eq!(interaction_lines(4), 1, "ceil(4/4)");
        assert_eq!(interaction_lines(5), 2, "ceil(5/4) (`:174`)");
        assert_eq!(interaction_lines(8), 2, "ceil(8/4)");
        assert_eq!(interaction_lines(9), 3, "ceil(9/4)");
        // One text line ("Hi" under 460 at the 8 px/char estimate).
        let five: Vec<String> = (0..5).map(|i| format!("B{i}")).collect();
        let panel5 = panel_rect(&lookups, screen, "Hi", five.len());
        // `:68`: 30 + 30·1 + 30·2 + max(0, 2·(2−1)) = 122.
        assert_eq!(panel5[3], 122.0);
        let rects = interaction_rects(&lookups, screen, "Hi", &five);
        let base_y = panel5[1] + panel5[3] - 22.0 * 2.0 + 2.0 - 4.0; // `:93`
        assert_eq!(rects[0][1], base_y);
        assert_eq!(rects[3][1], base_y, "the first row keeps the origin y");
        assert_eq!(rects[4][0], panel5[0] + 30.0, "`:105` — x resets");
        assert_eq!(rects[4][1], base_y + 22.0, "`:106` — num/4·22");
        // The ≤4 case is unchanged: one line, no y step.
        let four = &five[..4];
        let panel4 = panel_rect(&lookups, screen, "Hi", four.len());
        assert_eq!(panel4[3], 90.0, "30 + 30·1 + 30·1 + 0");
        let r4 = interaction_rects(&lookups, screen, "Hi", four);
        assert!(r4.iter().all(|r| r[1] == r4[0][1]));
    }
    /// W4-g58: `ReportHappiness` (`NPCInteractions.cs:289-312`) — the
    /// button's rect rides the Close button's right edge + 30
    /// (`NPCChatPanel.cs:135`), and its click replaces the chat line with
    /// the latched report while the talk latch stays.
    #[test]
    fn the_happiness_button_replaces_the_chat_text() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        // A housed Guide with a non-empty report — the Condition holds.
        let mut guide = Npc::new(crate::npc::NpcKind::Guide, 100.0, 100.0, 1, 0.0);
        guide.hp = guide.max_hp;
        guide.home = Some((6, 6));
        app.npcs.push(guide);
        app.player = Some(crate::player::Player::spawn(&app.world));
        app.set_talk_npc(Some(0));
        assert!(
            !app.shopping_settings.happiness_report.is_empty(),
            "GetShoppingSettings latched a report (`Player.cs:4389`)"
        );
        let report = app.shopping_settings.happiness_report.clone();
        app.npc_chat_text = "Hello there".to_string();
        let (sw, sh) = app.screen_size();
        let screen = Vec2::new(sw, sh);
        let close = close_button_rect(&app.lookups, screen, &app.npc_chat_text);
        let happy = live_button_rect(&app, screen, NpcChatInteraction::ReportHappiness)
            .expect("the Condition holds");
        // `:103-107` — the same row as Close (four buttons fit one row).
        assert_eq!(happy[1], close[1], "the same row (`:103-107`)");
        app.mouse_pos = Vec2::new(happy[0] + 2.0, happy[1] + 2.0);
        app.ui_left_press = true;
        app.handle_npc_chat_clicks();
        assert_eq!(app.talk_npc, Some(0), "the talk latch stays (`:305-311`)");
        assert_eq!(app.npc_chat_text, report, "npcChatText = HappinessReport (`:309`)");
        assert!(!app.ui_left_press, "the press is consumed (`:152`)");
        // The report ends with a trailing space — `string.Concat(…, " ")`
        // (`ShopHelper.cs:195`).
        assert!(app.npc_chat_text.ends_with(' '));
    }

    /// `ReportHappiness.Condition` (`NPCInteractions.cs:291-298`): a
    /// homeless NPC shows the Housing text instead — no Happiness button.
    #[test]
    fn the_homeless_npc_hides_the_happiness_button() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        let mut guide = Npc::new(crate::npc::NpcKind::Guide, 100.0, 100.0, 1, 0.0);
        guide.hp = guide.max_hp;
        guide.home = None; // homeless
        guide.homeless = true; // A08-0068: `Npc.homeless` alone
        app.npcs.push(guide);
        app.player = Some(crate::player::Player::spawn(&app.world));
        app.set_talk_npc(Some(0));
        assert!(crate::happiness::can_show_homeless_text(app.npcs.get(0)));
        // The Condition's first arm fails — the button never draws/hits.
        let (sw, sh) = app.screen_size();
        let cond = !crate::happiness::can_show_homeless_text(app.npcs.get(0))
            && !app.shopping_settings.happiness_report.is_empty();
        assert!(!cond);
        let off = live_interactions(&InteractionCtx {
            talk_kind: Some(crate::npc::NpcKind::Guide),
            talk_type: 22,
            happiness: cond,
            can_show_homeless: true,
            ..Default::default()
        });
        assert!(!off.contains(&NpcChatInteraction::ReportHappiness));
        // A homeless town NPC offers the housing button instead.
        assert!(off.contains(&NpcChatInteraction::RequestHome));
        // The Travelling Merchant is excluded from the homeless text
        // (`NPC.cs:94836-94838`) but his report is empty (`ProcessMood`'s
        // early return) — the second arm hides the button.
        let mut tm = Npc::new(crate::npc::NpcKind::TravellingMerchant, 100.0, 100.0, 1, 0.0);
        tm.hp = tm.max_hp;
        assert!(!crate::happiness::can_show_homeless_text(Some(&tm)));
    }

    /// `NPCInteractions.PetAnimal` (`NPCInteractions.cs:153-169`): the
    /// Condition is `NPCID.Sets.IsTownPet[TalkNPCType]` (`:157`) and the label
    /// `UI.PetTheAnimal` (`:162`); the row rides after the base list only while
    /// the gate holds.
    #[test]
    fn the_pet_row_gates_on_the_town_pet() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut cat = Npc::new(crate::npc::NpcKind::TownCat, 100.0, 100.0, 1, 0.0);
        cat.hp = cat.max_hp;
        let guide = Npc::new(crate::npc::NpcKind::Guide, 100.0, 100.0, 1, 0.0);
        let npcs = vec![cat, guide];
        assert!(is_town_pet_interaction(&npcs, Some(0)), "a town cat offers Pet");
        assert!(!is_town_pet_interaction(&npcs, Some(1)), "the Guide does not");
        assert!(!is_town_pet_interaction(&npcs, None));
        let none = live_interactions(&InteractionCtx::default());
        assert!(!none.contains(&NpcChatInteraction::PetAnimal));
        let with = live_interactions(&InteractionCtx {
            talk_kind: Some(crate::npc::NpcKind::TownCat),
            talk_type: 637,
            pet: true,
            ..Default::default()
        });
        assert!(with.contains(&NpcChatInteraction::PetAnimal), "Close + Pet");
        assert_eq!(pet_label(), crate::lang::text("UI.PetTheAnimal"));
    }

    /// `SetTalkNPC(-1)` resets `currentShoppingSettings` to `NotInShop`
    /// (`Player.cs:4383-4386`, `ShoppingSettings.cs:9-13`).
    #[test]
    fn the_talk_close_resets_the_shopping_settings() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        let mut guide = Npc::new(crate::npc::NpcKind::Guide, 100.0, 100.0, 1, 0.0);
        guide.hp = guide.max_hp;
        guide.home = Some((6, 6));
        app.npcs.push(guide);
        app.player = Some(crate::player::Player::spawn(&app.world));
        app.set_talk_npc(Some(0));
        assert!(!app.shopping_settings.happiness_report.is_empty());
        app.set_talk_npc(None);
        assert_eq!(app.shopping_settings.price_adjustment, 1.0);
        assert!(app.shopping_settings.happiness_report.is_empty());
    }

    /// W4-g58 final — `Utils.EaseOutBounce` (`Utils.cs:355-363`) and the
    /// hop lift (`Main.cs:41425-41431`): `1 − (1−t)²·|sin(4πt)|` sampled
    /// at the quarter points (the sin zeros make them exact), the lift
    /// `-56·0.25·(1−ease)` clamped at frame 80, and the `num4 == 0` gate
    /// (past frame 119 the hop does NOT repeat).
    #[test]
    fn the_portrait_hop_lift_matches_the_bounce() {
        // The ease at its exact quarter points: t=0 → 1, t=0.25 → 1−
        // 0.5625·|sin π| = 1, t=0.5 → 1, t=1 → 1 (the sin zeros); the
        // mid-bounce dips: t=0.125 → 1−0.765625·1 = 0.234375, t=0.375 →
        // 1−0.390625 = 0.609375, t=0.625 → 1−0.140625 = 0.859375.
        assert!((ease_out_bounce(0.0) - 1.0).abs() < 1e-12);
        assert!((ease_out_bounce(0.125) - 0.234375).abs() < 1e-12);
        assert!((ease_out_bounce(0.25) - 1.0).abs() < 1e-12);
        assert!((ease_out_bounce(0.375) - 0.609375).abs() < 1e-12);
        assert!((ease_out_bounce(0.5) - 1.0).abs() < 1e-12);
        assert!((ease_out_bounce(0.625) - 0.859375).abs() < 1e-12);
        assert!((ease_out_bounce(1.0) - 1.0).abs() < 1e-12);
        // The lift: frame 0 rests (ease 1 → lift 0); frame 10 (t=0.125)
        // lifts -14·(1−0.234375) = -10.71875 px (UP); frame 30 (t=0.375)
        // -14·0.390625 = -5.46875; frame 50 (t=0.625) -14·0.140625 =
        // -1.96875; frame 80+ clamps to t=1 → 0.
        assert_eq!(portrait_hop_lift(0), 0.0);
        assert!((portrait_hop_lift(10) - (-10.71875)).abs() < 1e-4);
        assert!((portrait_hop_lift(30) - (-5.46875)).abs() < 1e-4);
        assert!((portrait_hop_lift(50) - (-1.96875)).abs() < 1e-4);
        assert_eq!(portrait_hop_lift(80), 0.0);
        assert_eq!(portrait_hop_lift(119), 0.0);
        // The `num4 == 0` gate: frame 120 wraps num3 to 0 but num4 = 1 —
        // no second hop (the C# `flag = num4 == 0`, `:41415`/`:41425`).
        assert_eq!(portrait_hop_lift(120), 0.0);
        assert_eq!(portrait_hop_lift(130), 0.0);
        assert_eq!(portrait_hop_lift(1000), 0.0);
    }

    /// W4-g58 final — `Main.DoNPCPortraitHop` (`Main.cs:41755-41758`)
    /// resets the counter; the talk open hops (`Player.cs:4389`), the
    /// Happiness button hops (`NPCInteractions.cs:310`), and the counter
    /// ticks per drawn frame (`Main.cs:41388`/`:41405`).
    #[test]
    fn the_portrait_hop_resets_on_the_talk_and_the_report() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        let mut guide = Npc::new(crate::npc::NpcKind::Guide, 100.0, 100.0, 1, 0.0);
        guide.hp = guide.max_hp;
        guide.home = Some((6, 6));
        app.npcs.push(guide);
        app.player = Some(crate::player::Player::spawn(&app.world));
        // A mid-hop counter: the talk open resets it (`Player.cs:4389`).
        app.npc_chat_portrait_frame_counter = 57;
        app.set_talk_npc(Some(0));
        assert_eq!(app.npc_chat_portrait_frame_counter, 0, "the talk open hops");
        // The Happiness button's Interact hops again (`:310`).
        app.npc_chat_portrait_frame_counter = 42;
        app.npc_chat_text = "Hello there".to_string();
        let (sw, sh) = app.screen_size();
        let screen = Vec2::new(sw, sh);
        let happy = live_button_rect(&app, screen, NpcChatInteraction::ReportHappiness)
            .expect("the Condition holds");
        app.mouse_pos = Vec2::new(happy[0] + 2.0, happy[1] + 2.0);
        app.ui_left_press = true;
        app.handle_npc_chat_clicks();
        assert_eq!(app.npc_chat_portrait_frame_counter, 0, "the report hops");
        // The close does NOT hop (`Player.cs:4383` clears the provider;
        // the hop is inside the `nPC != null` arm).
        app.npc_chat_portrait_frame_counter = 9;
        app.set_talk_npc(None);
        assert_eq!(app.npc_chat_portrait_frame_counter, 9, "the close is hop-free");
    }

    /// A08-0152 — `NPCInteractions.cs:238-243`/`:263-268` (`TryAddCoins`) +
    /// `Main.cs:40921-41060` (tier colour) + `NPCChatPanel.cs:140-144` (106 px gap).
    #[test]
    fn a08_0152_try_add_coins_value_color_and_row_shift() {
        assert_eq!(tax_collector_coin_value(1_234_567, 1.0), 1_234_567);
        assert_eq!(tax_collector_coin_value(1_000_000, 1.5), 666_666);
        assert_eq!(tax_collector_coin_value(-5, 1.0), 0);
        assert_eq!(tax_collector_coin_value(100, 0.0), 0);
        assert_eq!(nurse_coin_value(150), 150);
        assert_eq!(nurse_coin_value(-1), 0);
        let tax_ctx = InteractionCtx {
            tax_money: 1_234_567,
            ..Default::default()
        };
        assert_eq!(
            coin_value_for(NpcChatInteraction::TaxCollectorCollectTaxes, &tax_ctx),
            1_234_567
        );
        let nurse_ctx = InteractionCtx {
            nurse_heal_cost: 42,
            ..Default::default()
        };
        assert_eq!(coin_value_for(NpcChatInteraction::NurseHeal, &nurse_ctx), 42);
        assert_eq!(coin_value_for(NpcChatInteraction::CloseChat, &nurse_ctx), 0);
        // `Main.cs:40973-40989`: highest tier picks RGB, scaled by
        // mouseTextColor/255 and truncated to a byte; A = mouseTextColor.
        assert_eq!(
            coin_tier_color(1_000_000, 255),
            [220.0 / 255.0, 220.0 / 255.0, 198.0 / 255.0, 1.0]
        );
        assert_eq!(
            coin_tier_color(25_000, 255),
            [224.0 / 255.0, 201.0 / 255.0, 92.0 / 255.0, 1.0]
        );
        assert_eq!(
            coin_tier_color(300, 255),
            [181.0 / 255.0, 192.0 / 255.0, 193.0 / 255.0, 1.0]
        );
        assert_eq!(
            coin_tier_color(42, 255),
            [246.0 / 255.0, 138.0 / 255.0, 96.0 / 255.0, 1.0]
        );
        let dim = coin_tier_color(1_000_000, 200);
        assert_eq!((dim[0] * 255.0).round() as u8, 172, "(byte)(220f * 200/255)");
        assert_eq!((dim[1] * 255.0).round() as u8, 172);
        assert_eq!((dim[2] * 255.0).round() as u8, 155, "(byte)(198f * 200/255)");
        assert_eq!(dim[3], 200.0 / 255.0, "A = mouseTextColor");
        // `NPCChatPanel.cs:140-144`: the coin button shifts the next by 106.
        let lookups = assets::Lookups::default();
        let screen = Vec2::new(1920.0, 1080.0);
        let labels = vec![
            "Tax".to_string(),
            "Close".to_string(),
            "Heal".to_string(),
            "Sign".to_string(),
        ];
        let plain = interaction_rects(&lookups, screen, "Hi", &labels);
        let coins = [1_000_000, 0, 42, 0];
        let shifted = interaction_rects_with_coins(&lookups, screen, "Hi", &labels, &coins);
        assert_eq!(shifted[0], plain[0], "the coin button itself does not move");
        assert_eq!(shifted[1][0], plain[1][0] + 106.0, "`rectangle.X += 106` (`:143`)");
        assert_eq!(shifted[2][0], plain[2][0] + 106.0, "the gap carries over");
        assert_eq!(shifted[3][0], plain[3][0] + 212.0, "two coin rows shift by 2×106");
        assert_eq!(shifted[1][1], plain[1][1], "same row (`num % 4`)");
    }

    /// A08-0153 — `Main.cs:44184`: `townNPC || type == 105/106/123/354/376/
    /// 579/453/589` NPCs show the chat bubble.
    #[test]
    fn a08_0153_bound_npc_bubble_shows_for_talkable_town_set() {
        let lookups = assets::Lookups::default();
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.player = Some(crate::player::Player::spawn(&app.world));
        let p = app.player.as_ref().unwrap();
        for kind in [
            crate::npc::NpcKind::BoundGoblin,
            crate::npc::NpcKind::BoundWizard,
            crate::npc::NpcKind::BoundMechanic,
            crate::npc::NpcKind::WebbedStylist,
            crate::npc::NpcKind::SleepingAngler,
            crate::npc::NpcKind::BartenderUnconscious,
            crate::npc::NpcKind::SleepingGolfer,
        ] {
            let mut n = Npc::new(kind, p.x + 16.0, p.y, 1, 0.0);
            n.hp = n.max_hp;
            let (w, h) = n.size();
            let over = Vec2::new(n.x + w * 0.5, n.y + h * 0.5);
            assert_eq!(
                bubble_npc(
                    std::slice::from_ref(&n),
                    app.player.as_ref(),
                    &lookups,
                    over,
                    false
                ),
                Some(0),
                "bound/rescuable kind {} shows the bubble (`:44184`)",
                kind.net_id()
            );
        }
        // A non-town critter still gets no bubble.
        let mut bunny = Npc::new(crate::npc::NpcKind::Bunny, p.x + 16.0, p.y, 1, 0.0);
        bunny.hp = bunny.max_hp;
        let (w, h) = bunny.size();
        let over = Vec2::new(bunny.x + w * 0.5, bunny.y + h * 0.5);
        assert_eq!(
            bubble_npc(&[bunny], app.player.as_ref(), &lookups, over, false),
            None
        );
    }

    /// A08-0154 — `Main.cs:44288-44292`: reverse gravity mirrors the NPC chat
    /// bubble's Y about `screenHeight` and flips it vertically.
    #[test]
    fn a08_0154_npc_chat_bubble_mirrors_y_under_reverse_gravity() {
        let screen_h = 720.0;
        let chat_h = 46.0;
        // zoom 1: pos y = (y_world - camera) + screen/2 = 460 (the C# pre-matrix
        // `num2 = npc.y - Chat.Height() - screenPosition.Y`); mirror
        // 720 - 460 - 46 = 214.
        let y = 100.0 + screen_h * 0.5;
        assert_eq!(bubble_y_mirrored(y, screen_h, chat_h, 1.0), 214.0);
        // zoom 1.5 on a 900-tall screen: y = 50*1.5 + 450 = 525 → 900 - 46*1.5 - 525 = 306.
        let y_z = 50.0 * 1.5 + 900.0 * 0.5;
        assert_eq!(bubble_y_mirrored(y_z, 900.0, chat_h, 1.5), 306.0);
        // Source pin: reads `player.grav_dir`, V-flips the UV, mirrors the Y.
        let src = include_str!("npc_chat.rs");
        let start = src.find("pub(crate) fn draw_bubble(").expect("draw_bubble");
        let end = src[start..].find("pub(crate) fn bubble_y_mirrored(").expect("helper") + start;
        let body = &src[start..end];
        assert!(body.contains("player.is_some_and(|p| p.grav_dir != 1.0)"));
        assert!(body.contains("flip_uv_v(uv, true)"));
        assert!(body.contains("bubble_y_mirrored(pos[1], screen.y, chat_h, zoom)"));
    }

    /// A08-0155 — `Main.cs:46971-46974`: the sign bubble mirrors `num2` when
    /// `gravDir == -1` (`screenHeight - num2 - 32`) before the zoom matrix.
    /// (A08-0370 moved the anchor math into [`sign_bubble_anchor`].)
    #[test]
    fn a08_0155_sign_bubble_mirrors_y_under_reverse_gravity() {
        let screen = Vec2::new(1600.0, 900.0);
        let zoom = 1.5;
        let screen_pos = Vec2::new(100.0, 100.0);
        // C#: v = (int)(400 - 100) = 300 → v' = 900 - 300 - 32 = 568;
        // y = (568 - 22 - ty)*1.5 with ty = round(450 - 450/1.5) = 150 → 594.
        let [_, y] = sign_bubble_anchor(screen_pos, screen, zoom, 0, 400, true);
        assert_eq!(y - 22.0 * zoom, 594.0);
        let src = include_str!("npc_chat.rs");
        let start = src.find("pub(crate) fn draw_sign_bubble(").expect("draw_sign_bubble");
        let end = src[start..].find("pub(crate) fn sign_bubble_anchor(").expect("helper") + start;
        let body = &src[start..end];
        assert!(body.contains("p.grav_dir == -1.0,"));
        assert!(body.contains("sign_bubble_anchor("));
    }

    /// A08-0370 — `Main.cs:46969-46970` + `GameInterfaceLayer.cs:23-27`:
    /// the sign anchor truncates `signX − screenPosition.X` before the zoom
    /// matrix and subtracts the rounded `translation = round(screen/2 −
    /// screen/(2·zoom))` (`SpriteViewMatrix.cs:149-154`).
    #[test]
    fn a08_0370_sign_bubble_uses_screen_position_and_zoom_translation() {
        // 1600x900, zoom 1.5: translation.x = round(800 - 800/1.5) = 267;
        // screenPos 0, signX 1000 → C# (1000 - 267)*1.5 = 1099.5.
        let screen = Vec2::new(1600.0, 900.0);
        let [x, y] = sign_bubble_anchor(Vec2::ZERO, screen, 1.5, 1000, 300, false);
        assert_eq!(x, 1099.5);
        assert_eq!(y, (300.0 - 150.0) * 1.5); // ty = round(450 - 300) = 150
        // Truncation is on `signX - screenPosition.X` before translation.
        let [x2, _] = sign_bubble_anchor(Vec2::new(10.9, 0.0), screen, 1.5, 1000, 0, false);
        assert_eq!(x2, (989.0 - 267.0) * 1.5);
        let src = include_str!("npc_chat.rs");
        let start = src.find("pub(crate) fn draw_sign_bubble(").expect("draw_sign_bubble");
        let end = src[start..].find("pub(crate) fn sign_bubble_anchor(").expect("helper") + start;
        let body = &src[start..end];
        assert!(body.contains("let screen_pos = camera - screen * 0.5;"));
        assert!(body.contains("sign_bubble_anchor("));
        assert!(!body.contains("dx * zoom + screen.x * 0.5"));
    }

    /// C0990 — `ChatManager.cs:337` shadow colour is `(0,0,0,num)`, equal to
    /// XNA `Color.Black` only at `num == 255`; when `num < 255` glyph/item
    /// snippets are drawn in every shadow pass (`GlyphTagHandler.cs:123`,
    /// `ItemTagHandler.cs:42`).
    #[test]
    fn a5_c0990_shadow_pass_draws_glyph_and_item_when_num_below_255() {
        assert_eq!(shadow_unique_color(254), Some([0.0, 0.0, 0.0, 254.0 / 255.0]));
        assert_eq!(shadow_unique_color(170), Some([0.0, 0.0, 0.0, 170.0 / 255.0]));
        assert_eq!(shadow_unique_color(0), Some([0.0, 0.0, 0.0, 0.0]));
        assert_eq!(shadow_unique_color(255), None, "shadow == Color.Black: skipped");
        let src = include_str!("npc_chat.rs");
        let start = src.find("for [dx, dy] in SHADOW_RING {").expect("shadow ring");
        let rest = &src[start..];
        let first_sx = rest.find("let mut sx = lx;").expect("shadow pass cursor");
        let fill = first_sx
            + 1
            + rest[first_sx + 1..]
                .find("let mut sx = lx;")
                .expect("fill pass");
        let body = &rest[..fill];
        assert!(body.contains("draw_chat_glyph("), "glyph silhouette in shadow pass");
        assert!(body.contains("draw_chat_item_icon("), "item icon in shadow pass");
    }

    /// A08-0367 — `ColorTagHandler.cs:16` + `PlainTagHandler.cs:20-23`:
    /// `[c/HEX:…]` snippets keep an opaque colour (A = 255), while plain/name
    /// runs inherit the panel's `num` alpha; the panel draw honours the split.
    #[test]
    fn a08_0367_color_tag_spans_are_opaque_in_npc_dialog() {
        let spans = crate::chat::parse_message(
            "[c/FF0000:red] plain [n:Bob] [c/00FF00:ok]",
            [200, 200, 200],
        );
        assert!(spans[0].has_opaque_color(), "[c/..] is opaque");
        assert!(!spans[1].has_opaque_color(), "plain run keeps base alpha");
        assert!(!spans[2].has_opaque_color(), "[n:..] keeps base alpha");
        assert!(!spans[3].has_opaque_color(), "plain separator keeps base alpha");
        assert!(spans[4].has_opaque_color(), "second [c/..] span");
        // A failed hex parse still returns default White (A = 255).
        let bad = crate::chat::parse_message("[c/NOTHEX:x]", [200, 200, 200]);
        assert!(bad[0].has_opaque_color());
        // An escaped literal is plain text, not a colour tag.
        let lit = crate::chat::parse_message("\\[c/FF0000:hi]", [200, 200, 200]);
        assert!(lit.iter().all(|s| !s.has_opaque_color()));
        let src = include_str!("npc_chat.rs");
        let start = src.find("pub(crate) fn draw_panel(").expect("draw_panel");
        let end = src[start..].find("fn draw_interactions(").expect("end") + start;
        assert!(src[start..end].contains("if span.has_opaque_color() { 1.0 } else { alpha }"));
    }

    /// A08-0368 — `NPCChatPanel.cs:252` + `Main.cs:1955` + `ChatColors.cs:13`:
    /// the IME composition line draws in opaque `imeCompositionStringColor`
    /// (`new Color(255, 240, 20)`, A = 255), not the panel's `num` alpha.
    #[test]
    fn a08_0368_ime_composition_is_opaque() {
        let c = ime_composition_color();
        assert_eq!(c[0], 1.0);
        assert_eq!(c[1], 240.0 / 255.0);
        assert_eq!(c[2], 20.0 / 255.0);
        assert_eq!(c[3], 1.0, "A = 255 → opaque composition and shadow");
        let src = include_str!("npc_chat.rs");
        let start = src.find("let ime_color = ime_composition_color();").expect("ime colour");
        let end = src[start..].find(");").expect("call end") + start;
        let call = &src[start..end];
        assert!(call.contains("ime_color"));
        assert!(call.contains("ime_composition"));
    }

    /// A08-0369 — `NPCChatPanel.cs:20-22,256-260`: the sign editor's caret
    /// uses the panel's own private `textBlinkerCount/State` (`App::npc_chat_blinker`),
    /// not the shared `Main.instance.textBlinkerCount/State` (`App::text_blinker`).
    #[test]
    fn a08_0369_sign_editor_uses_its_own_blinker() {
        let draw = include_str!("../app/frame/draw.rs");
        assert_eq!(
            draw.matches("&mut self.npc_chat_blinker,").count(),
            2,
            "draw_hud call + sign-keyboard draw_panel call pass the panel blinker"
        );
        assert!(
            !draw.contains("&mut *chest_panel.blinker,\n                &chat_ctx,"),
            "the dialog panel must not share the chest/chat blinker"
        );
        let ui = include_str!("mod.rs");
        assert!(ui.contains("npc_chat_blinker: &mut chest::TextBlinker,"));
        let panel = ui.find("npc_chat::draw_panel(").expect("draw_panel call");
        let call = &ui[panel..panel + 400];
        assert!(call.contains("npc_chat_blinker,"));
        let app = include_str!("../app/mod.rs");
        assert!(app.contains("pub(crate) npc_chat_blinker: ui::chest::TextBlinker,"));
    }

    /// A08-0366 — `NPCInteractions.cs:358-364`: the Truffle housing line
    /// substitutes `talkNPC.FullName` (`NPC.cs:6760-6770`), not the TypeName.
    #[test]
    fn a08_0366_truffle_request_home_uses_talk_npc_full_name() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let ctx = InteractionCtx {
            talk_kind: Some(crate::npc::NpcKind::Truffle),
            talk_type: 160,
            ..Default::default()
        };
        let named = request_home_text(&ctx, Some("Andrew the Truffle"));
        assert!(named.contains("Andrew the Truffle"), "{named}");
        assert!(!named.contains("{NPCName}"), "{named}");
        let fallback = request_home_text(&ctx, None);
        let truffle = crate::lang::npc_name(160);
        assert!(fallback.contains(&truffle), "{fallback}");
        assert_ne!(fallback, named);
    }

    /// A08-0185 — `OldManCurse.Condition` (`NPCInteractions.cs:175-178`)
    /// reads `!Main.IsItDay()`, and `Main.IsItDay()` (`Main.cs:64539-64546`)
    /// is hard-false under `remixWorld`; all `InteractionCtx` builders share
    /// the gate.
    #[test]
    fn a08_0185_is_it_day_matches_remix_rule_and_builders_use_it() {
        let mut w = tr_core::World::new("t".into(), 64, 800);
        w.day_time = true;
        assert!(is_it_day(&w), "day is day outside Remix");
        w.seeds |= tr_core::seeds::SeedFlags::REMIX;
        assert!(!is_it_day(&w), "Remix day is !IsItDay()");
        w.day_time = false;
        assert!(!is_it_day(&w), "night is never day");
        let night = InteractionCtx {
            talk_type: 37,
            is_day: false,
            ..Default::default()
        };
        assert!(live_interactions(&night).contains(&NpcChatInteraction::OldManCurse));
        let day = InteractionCtx {
            talk_type: 37,
            is_day: true,
            ..Default::default()
        };
        assert!(!live_interactions(&day).contains(&NpcChatInteraction::OldManCurse));
        let chat = include_str!("npc_chat.rs");
        let needle = ["is_day: ", "is_it_day(world),"].concat();
        assert_eq!(chat.matches(needle.as_str()).count(), 1);
        assert!(include_str!("mod.rs").contains("is_day: npc_chat::is_it_day(world),"));
        assert!(include_str!("../app/clicks.rs")
            .contains("is_day: ui::npc_chat::is_it_day(&self.world),"));
    }
}
// g49 — the Dryad-status helpers (`dryad_status_active`,
// `dryad_status_button_rect`) and their `button_rect_at`/`label_width`
// collaborators were dead: nothing called them. `DryadPurification`
// (`NPCInteractions.cs:105-130`, registered `:519`) now rides the unified
// interaction row (`NpcChatInteraction::DryadPurification`, label
// `Lang.inter[49]`, click arm in `app/clicks.rs`), and the purity report is
// `lang::dryad_world_status_dialog`; keep those legacy helpers removed.
