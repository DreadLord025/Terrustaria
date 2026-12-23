//! The OS text clipboard behind the character creator's Copy/Paste buttons —
//! the port of `Platform.Get<IClipboard>().Value` (`Platform`/`IClipboard` live in
//! the ReLogic dependency, not in `decompiled/Terraria`), which `UICharacterCreation`
//! reads and writes at `decompiled/Terraria/GameContent/UI/States/UICharacterCreation.cs`:
//! `:1361` (Click_CopyHex), `:1367` (Click_PasteHex), `:1432` (Click_CopyPlayerTemplate)
//! and `:1440` (Click_PastePlayerTemplate).
//!
//! The C# routes this through the `Platform` service locator; the front-end is
//! the only caller, so the port keeps it as a stateless free-function bridge
//! rather than parking a service in `App`. Backed by `arboard`: clipboard access
//! is process-wide OS state, not game state, so nothing here participates in the
//! deterministic step or the frame cache. Failure (no clipboard, no text) is
//! silent, like every other platform-service path in the port.

use arboard::Clipboard;

/// `IClipboard.Value`'s getter (`Platform.Get<IClipboard>().Value`): the current
/// clipboard text, or `None` when the clipboard is unavailable (an empty text
/// clipboard yields `Some("")`, matching C# passing the raw string to its parser).
pub fn get_text() -> Option<String> {
    Clipboard::new().ok().and_then(|mut c| c.get_text().ok())
}

/// `IClipboard.Value`'s setter: replaces the clipboard text. A missing clipboard
/// is a silent no-op.
pub fn set_text(text: &str) {
    if let Ok(mut c) = Clipboard::new() {
        let _ = c.set_text(text.to_owned());
    }
}
