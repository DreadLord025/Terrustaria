//! The element identities the two select screens' hit order needs — the C#'s
//! `UIElement` references that `UserInterface.InputPointerCache` holds
//! (`UserInterface.cs:21`, `:23`), without a retained tree.
//!
//! A card's `OnLeftDoubleClick` → `PlayGame` (`UICharacterListItem.cs:69-70`,
//! `UIWorldListItem.cs:70`/`:100`) is the only double-click user in 1.4.5.8, and it
//! needs the *same* element hit twice inside 500 ms — which a per-frame
//! recompute cannot answer, hence the ids. The hit order itself is
//! `super::framework::get_element_at` (`UIElement.cs:330-358`).

/// The `New` fat button (`UICharacterSelect.cs:76-84`), the screen's last
/// appended child — so it wins a click from anything under it.
pub const NEW: u32 = 1;
/// The `Back` fat button (`:66-74`), appended just before New.
pub const BACK: u32 = 2;
/// The attached list scrollbar's handle (`UIScrollbar.cs:114-121`). It owns a
/// hover identity but no card action.
pub const SCROLLBAR: u32 = 0;
/// A select screen's `UI.SelectPlayer`/`UI.SelectWorld` header panel
/// (`UICharacterSelect.cs:59-64`, `UIWorldSelect.cs:62-67`). It is appended
/// after the list container and before Back/New, so the reverse walk lets it
/// swallow a click in its rect — the ~3.6 px strip over the first card's top
/// on both screens. It has no handler, so the click is dead. A sentinel id,
/// kept clear of the scrollbar (0) and the card block.
pub const HEADER: u32 = u32::MAX;
/// The first card id; card `i`'s body and its four non-cloud buttons occupy
/// `CARD_BASE + i*PARTS .. CARD_BASE + i*PARTS + PARTS`.
pub const CARD_BASE: u32 = 3;
/// The body plus the four non-cloud `UICharacterListItem` buttons. The C#
/// card appends a fifth, conditional Cloud button between Favorite and Rename
/// (`UICharacterListItem.cs:90-101`, only when `SocialAPI.Cloud != null`);
/// the port has no cloud account, so that button is not created and `PARTS`
/// stays 5 (see `char_select::BUTTON_CLOUD`).
pub const PARTS: u32 = 5;
/// The card `UIPanel` itself.
pub const PART_BODY: u32 = 0;
/// `ButtonPlay`.
pub const PART_PLAY: u32 = 1;
/// `ButtonFavorite*`.
pub const PART_FAVORITE: u32 = 2;
/// `ButtonRename`.
pub const PART_RENAME: u32 = 3;
/// `ButtonDelete`.
pub const PART_DELETE: u32 = 4;

/// The id of card `i`'s `part` — stable for as long as the list keeps its order
/// (the sort re-lists on a favourite toggle, and the ids follow the rows).
pub const fn card_part(card: usize, part: u32) -> u32 {
    CARD_BASE + card as u32 * PARTS + part
}

/// The mixed-seed overlay's id for card `i` in a list of `cards` rows. The
/// overlay is a child of the card icon (`UIWorldListItem.cs:84-94`), not a
/// `UIWorldListItem` part, so its ids sit in a block after every card's
/// `PARTS` range. A click on it bubbles to the card but is not the card panel
/// itself, so `PlayGame`'s `listeningElement == evt.Target` double-click guard
/// fails there (row 13 of `reviews/deep_ui_world.md`).
pub const fn mixed_overlay(card: usize, cards: usize) -> u32 {
    CARD_BASE + cards as u32 * PARTS + card as u32
}

/// The extra `UICharacterListItem` children outside the five-part block: the
/// 59x58 `UICharacter` preview (`UICharacterListItem.cs:67-71`) and its two
/// hover labels (`:124-134`).
pub const EXTRA_PARTS: u32 = 3;
/// The `_playerPanel` preview — it owns its own `OnLeftDoubleClick` →
/// `PlayGame` (`UICharacterListItem.cs:69`).
pub const EXTRA_PREVIEW: u32 = 0;
/// The left hover label (`_buttonLabel`, `UICharacterListItem.cs:124-128`).
pub const EXTRA_LABEL: u32 = 1;
/// The right-aligned delete hover label (`_deleteButtonLabel`,
/// `UICharacterListItem.cs:129-134`).
pub const EXTRA_DELETE_LABEL: u32 = 2;

/// The id of card `card`'s extra child `slot` in a list of `cards` rows. The
/// block starts after every card's `PARTS` range, like [`mixed_overlay`], so a
/// card-decomposition (`(id - CARD_BASE) / PARTS`) can never swallow it.
pub const fn card_extra(card: usize, cards: usize, slot: u32) -> u32 {
    CARD_BASE + cards as u32 * PARTS + card as u32 * EXTRA_PARTS + slot
}
