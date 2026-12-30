//! The chat — `Main.drawingPlayerChat`/`Main.chatText` plus the
//! `RemadeChatMonitor` log and the single-player command processor
//! (`Chat/ChatCommandProcessor.cs`, `Chat/Commands/*`).
//!
//! The port is single-player (`netMode == 0`): `CreateOutgoingMessage` +
//! `ProcessIncomingMessage` fold into one `send` pass, and the broadcast
//! becomes a monitor append (`ChatHelper.DisplayMessage`, `:81-99` — the
//! name tag prefix rides the author byte).

/// `ChatColors.cs` — the palette the ported messages use.
pub const COLOR_BOSS_OR_EVENT: [u8; 3] = [175, 75, 255];
pub const COLOR_NPC_TRAVEL: [u8; 3] = [50, 125, 255];
pub const COLOR_WORLD: [u8; 3] = [50, 255, 130];
pub const COLOR_DEATH: [u8; 3] = [255, 25, 25];
pub const COLOR_SERVER_MESSAGE: [u8; 3] = [255, 240, 20];
pub const COLOR_COMMAND: [u8; 3] = [250, 250, 0];
pub const COLOR_ERROR: [u8; 3] = [250, 0, 0];

/// `Player.KillMe`'s broadcast literal (`Player.cs:39301`):
/// `new Color(225, 25, 25)` — **not** `ChatColors.Death` (255, 25, 25,
/// which the `/death` commands use, K8-8).
pub const COLOR_DEATH_BROADCAST: [u8; 3] = [225, 25, 25];

/// `Main.mcColor` (`Main.cs:984`): `new Color(1f, 0.6f, 0f)` → the
/// truncating `(int)(c * 255)` ctor → (255, 153, 0). Mediumcore chat colour
/// (`Player.ChatColor()`, `Player.cs:35074-35082`, K8-7).
pub const COLOR_MEDIUMCORE: [u8; 3] = [255, 153, 0];
/// `Main.hcColor` (`Main.cs:986`): `new Color(1f, 0.15f, 0.1f)` →
/// (255, 38, 25). Hardcore chat colour (K8-7).
pub const COLOR_HARDCORE: [u8; 3] = [255, 38, 25];

/// `Player.ChatColor()` (`Player.cs:35074-35082`): difficulty 1 → `mcColor`,
/// 2 → `hcColor`, everything else (classic/Journey) → `Color.White`.
pub fn chat_color(difficulty: u8) -> [u8; 3] {
    match difficulty {
        1 => COLOR_MEDIUMCORE,
        2 => COLOR_HARDCORE,
        _ => [255, 255, 255],
    }
}

/// `Main.teamColor[t]` (`Main.cs:6657-6662`): white (no team) then red,
/// green, blue, yellow, pink. The Party chat fan-out reads it
/// (`PartyChatCommand.cs:14`).
pub fn team_color(team: u8) -> [u8; 3] {
    const COLORS: [[u8; 3]; 6] = [
        [255, 255, 255],
        [218, 59, 59],
        [59, 218, 85],
        [59, 149, 218],
        [242, 221, 100],
        [224, 100, 242],
    ];
    COLORS[(team as usize).min(5)]
}

/// `NameTagHandler.GenerateTag` (`NameTagHandler.cs:13-16`): `[n:name]` with
/// `[`/`]` escaped so `NameTagHandler.Parse` (`:7-11`) round-trips them.
pub fn name_tag(name: &str) -> String {
    format!("[n:{}]", name.replace('[', "\\[").replace(']', "\\]"))
}

/// The en-US `ChatCommand.*` prefixes (`en-US.Game.json:205-220`, with the
/// `LegacyMultiplayer.6/8/21` copy commands expanded: `/playing`, `/roll`,
/// `/players`) — the `LocalizedText.EnglishValue` half of
/// `LocalizedText.ParseCommandPrefix` (`LocalizedText.cs:186-193`).
/// `(ChatCommandAttribute name, key, en-US value)` in
/// `ChatInitializer.cs:19-29` registration order; the `_0`/`_1` twins come
/// from `AddCommand`'s `FindAll` prefix scan (`ChatCommandProcessor.cs:31-38`).
const EN_COMMAND_PREFIXES: [(&str, &str, &str); 14] = [
    ("Party", "ChatCommand.Party", "/p"),
    ("Roll", "ChatCommand.Roll", "/roll"),
    ("Emote", "ChatCommand.Emote", "/me"),
    ("Playing", "ChatCommand.Playing_0", "/playing"),
    ("Playing", "ChatCommand.Playing_1", "/players"),
    ("RPS", "ChatCommand.RPS", "/rps"),
    ("Emoji", "ChatCommand.Emoji_0", "/emoji"),
    ("Emoji", "ChatCommand.Emoji_1", "/e"),
    ("Help", "ChatCommand.Help", "/help"),
    ("Death", "ChatCommand.Death", "/death"),
    ("PVPDeath", "ChatCommand.PVPDeath", "/pvpdeath"),
    ("AllDeath", "ChatCommand.AllDeath", "/alldeath"),
    ("AllPVPDeath", "ChatCommand.AllPVPDeath", "/allpvpdeath"),
    ("BossDamage", "ChatCommand.BossDamage", "/bossdamage"),
];

/// The en-US `EmojiName.<const>` display values keyed by `EmoteID` id (the
/// `EMOTE_NAMES` order, `emotes.rs:19-170`): the `EnglishValue` of the
/// `EmojiCommand.<const>` aliases (`EmojiCommand.cs:33-40`, the outgoing
/// `ParseCommandPrefix` half). `emotes::resolve` reads the manager's own
/// `EnglishValue` (`lang::english_text`).
const EN_EMOJI_NAMES: [&str; 151] = [
    "heart", "angry", "cry", "alert", "rain", "lightning",
    "rainbow", "ring", "poison", "burn", "silent", "curse",
    "bee", "slime", "tree", "laugh", "fear", "music",
    "bloodmoon", "eclipse", "pumpkinmoon", "frostmoon", "sky", "surface",
    "jungle", "crimson", "corruption", "hallow", "desert", "beach",
    "rockbiome", "lavabiome", "snow", "scissorswins", "rockwins", "paperwins",
    "scissors", "rock", "paper", "eoc", "eow", "boc",
    "queenbee", "skeletron", "wof", "destroyer", "skeletronprime", "twins",
    "plantera", "golem", "fishron", "kingslime", "cultist", "moonlord",
    "mourningwood", "pumpking", "everscream", "icequeen", "santank", "pirateship",
    "martianship", "zombie", "bunny", "butterfly", "goblin", "deadeye",
    "snowman", "spider", "bird", "mouse", "goldfish", "martian",
    "skeleton", "lifepotion", "manapotion", "soup", "cookedfish", "ale",
    "sword", "fishingrod", "bugnet", "dynamite", "minishark", "cog",
    "tombstone", "goldpile", "diamondring", "confused", "kiss", "sleep",
    "pickaxe", "run", "kicking", "fight", "hungry", "sunny",
    "cloudy", "storming", "blizzard", "meteor", "fire", "merchant",
    "nurse", "armsdealer", "dryad", "guide", "oldman", "demo",
    "clothier", "tinkerer", "wizard", "mechanic", "santa", "truffle",
    "steampunker", "dyetrader", "partygirl", "cyborg", "painter", "witchdoctor",
    "pirate", "stylist", "travelingmerchant", "angler", "skeletonmerchant", "taxcollector",
    "present", "balloon", "cake", "partyhat", "bartender", "beer",
    "defendermedal", "oldonesarmy", "sad", "mad", "happy", "wink",
    "scowl", "silly", "golfer", "zoologist", "zoologistfox", "eol",
    "queenslime", "princess", "peckish", "hunger", "starving", "lucy",
    "deerclops",
];

/// The active-culture `Language.GetText(key).Value`, falling back to the
/// shipped en-US row when no locale files are loaded (the key would
/// otherwise read as itself, `LanguageManager.GetTextValue`).
fn localized_or(key: &str, english: &str) -> String {
    if crate::lang::exists(key) {
        crate::lang::text(key)
    } else {
        english.to_string()
    }
}

/// A08-0224 — one character's `CultureInfo.InvariantCulture` ignore-case fold
/// for `Utils.ParseCommandPrefix` (`Utils.cs:2986`): the per-char lowercase,
/// with `ß`/`ẞ` expanded to `ss` like the NLS invariant sort table (the C#
/// `StartsWith(..., ignoreCase: true, InvariantCulture)` treats `ß`≡`ss`).
fn command_case_fold(c: char) -> String {
    if matches!(c, 'ß' | 'ẞ') {
        "ss".to_string()
    } else {
        c.to_lowercase().collect()
    }
}

/// `Utils.ParseCommandPrefix` (`Utils.cs:2983-3000`): case-insensitive
/// (`CultureInfo.InvariantCulture`) prefix match, then end-of-string or
/// exactly one space; the remainder is everything after that single space
/// (extra spaces stay).
fn parse_command_prefix(text: &str, prefix: &str) -> Option<String> {
    if prefix.is_empty() {
        return None;
    }
    let folded_prefix: String = prefix.chars().map(command_case_fold).collect();
    let mut folded = String::new();
    let mut end = None;
    for (i, c) in text.char_indices() {
        folded.push_str(&command_case_fold(c));
        if !folded_prefix.starts_with(&folded) {
            return None;
        }
        if folded.len() == folded_prefix.len() {
            end = Some(i + c.len_utf8());
            break;
        }
    }
    let end = end?;
    if end == text.len() {
        return Some(String::new());
    }
    if !text[end..].starts_with(' ') {
        return None;
    }
    Some(text[end + 1..].to_string())
}

/// `LocalizedText.ParseCommandPrefix` (`LocalizedText.cs:186-193`): the
/// active-culture `Value` first, then the `EnglishValue`.
fn parse_localized_prefix(text: &str, localized: &str, english: &str) -> Option<String> {
    parse_command_prefix(text, localized).or_else(|| parse_command_prefix(text, english))
}

/// `ChatCommandProcessor.CreateOutgoingMessage` (`ChatCommandProcessor.cs:82-97`):
/// map the typed line to the C# command name (its `ChatCommand("…")`
/// attribute) and the command's remainder. Every registered `ChatCommand.*`
/// prefix is matched in the active culture AND through its en-US
/// `EnglishValue` (`LocalizedText.ParseCommandPrefix`), so `/в hi`,
/// `/помощь`, `/игроки`, `/э heart` resolve in a Russian locale and `/p`,
/// `/help`, `/players`, `/e` still do in every culture. No prefix matches =>
/// the default `Say` carries the whole line verbatim (`ChatMessage(string)`
/// sets `CommandId = Say`, `ChatMessage.cs:16-21`). The client sends this
/// pair so the host dispatches by id instead of re-parsing raw text (F2).
pub fn outgoing_command(raw: &str) -> (String, String) {
    for (name, key, english) in EN_COMMAND_PREFIXES {
        let localized = localized_or(key, english);
        if let Some(rest) = parse_localized_prefix(raw, &localized, english) {
            return (name.to_string(), rest);
        }
    }
    // `_aliases` (`EmojiCommand.PrepareAliases`, `EmojiCommand.cs:33-40`):
    // `Language.GetText("EmojiCommand." + EmoteID name)` with a resolver
    // answering `"{ChatCommand.Emoji_1} {EmojiName.<const>}"` in the active
    // culture. `CreateOutgoingMessage` re-parses that string (`:92-95`), so
    // a match is the `Emoji` command with the localized `EmojiName.<const>`
    // remainder. The alias key exists in every shipped Game.json; its Value
    // is the copy-expanded `"/" + localized EmojiName`, its EnglishValue
    // `"/" + en-US EmojiName`.
    for (id, name) in crate::emotes::EMOTE_NAMES {
        let key = format!("EmojiCommand.{name}");
        let english_raw = EN_EMOJI_NAMES.get(id as usize).copied().unwrap_or("");
        let localized = if crate::lang::exists(&key) {
            crate::lang::text(&key)
        } else {
            String::new()
        };
        let matched = (!localized.is_empty()
            && parse_command_prefix(raw, &localized).is_some())
            || (!english_raw.is_empty()
                && parse_command_prefix(raw, &format!("/{english_raw}")).is_some());
        if matched {
            // `Language.GetTextValue("EmojiName." + name)` of the alias fn.
            return (
                "Emoji".to_string(),
                crate::lang::text(&format!("EmojiName.{name}")),
            );
        }
    }
    ("Say".to_string(), raw.to_string())
}

/// `EmojiCommand.ProcessOutgoingMessage`'s argument lookup
/// (`EmojiCommand.cs:53-75`): the `int.TryParse` arm, the localized
/// `EmojiName.<const>` `Value` match and the `LocalizedText.EqualsCommand`
/// (`LocalizedText.cs:176-184`) en-US `EnglishValue` fallback all live in
/// [`crate::emotes::resolve`]; so `/э heart` still resolves in a Russian
/// locale. The argument is the raw remainder (no Trim): only the numeric
/// branch tolerates whitespace, like `int.TryParse` (`:54`).
pub(crate) fn resolve_emoji_argument(arg: &str) -> Option<i32> {
    crate::emotes::resolve(arg)
}

/// `ChatCommandProcessor.CreateOutgoingMessage`'s `ProcessOutgoingMessage`
/// (`ChatCommandProcessor.cs:82-90`) vs `ProcessIncomingMessage` (`:99-111`):
/// `RPS` and `Emoji` act **only** on the sending side; their incoming arm is
/// empty (`RockPaperScissorsCommand.cs:8-10`, `EmojiCommand.cs:42-44`). A
/// client resolves/sends `120` (`C2s::Emoji`) instead of relaying the chat
/// command, and the host ignores a relayed copy.
pub fn command_runs_on_outgoing_side(command: &str) -> bool {
    matches!(command, "RPS" | "Emoji")
}

/// `RemadeChatMonitor.cs:13` — the log keeps 500 lines.
const MESSAGE_CAP: usize = 500;

/// `ChatMessageContainer.cs:33` — `SetContents` arms `_timeLeft = 600`:
/// ten seconds of corner visibility at the 60 Hz update rate. The vanilla
/// "fade" is this binary visibility gate, not an alpha decay — the line
/// draws at full color until the timer hits zero, then only the open chat
/// shows it (`CanBeShownWhenChatIsClosed`, `ChatMessageContainer.cs:23`).
pub const MESSAGE_SHOW_TIME: u32 = 600;

/// `RemadeChatMonitor.cs:25` — `_showCount = 10`: the draw window, open or
/// closed (the screen-fit `showCount` recompute is `LegacyChatMonitor`'s,
/// not the monitor `Main` installs — `Main.cs:67239`).
pub const SHOW_COUNT: usize = 10;

/// `ChatMessageContainer.cs:70` — `Utils.WordwrapStringSmart(..., 10)`: a
/// container wraps into at most ten rows.
pub const MAX_CHAT_LINES: usize = 10;

/// `Main.ChatLineWidthLimit` (`Main.cs:3035`):
/// `(int)((float)screenWidth * (1f / UIScale)) - 320`. The whole log re-wraps
/// when this changes (`RemadeChatMonitor.Update` `:117-124`).
pub fn chat_line_width_limit(screen_width: f32, ui_scale: f32) -> i32 {
    (screen_width * (1.0f32 / ui_scale)) as i32 - 320
}

/// `Colors.Rarity*` (`ID/Colors.cs:96-104`) and the default mouse-text
/// tint, used by `ItemTagHandler.ItemSnippet`'s `ItemRarity.GetColor`
/// (`ItemRarity.cs:27-35`, K8-17).
const COLOR_RARITY_AMBER: [u8; 3] = [255, 175, 0];
const COLOR_RARITY_TRASH: [u8; 3] = [130, 130, 130];
const COLOR_RARITY_BLUE: [u8; 3] = [150, 150, 255];
const COLOR_RARITY_GREEN: [u8; 3] = [150, 255, 150];
const COLOR_RARITY_ORANGE: [u8; 3] = [255, 200, 150];
const COLOR_RARITY_RED: [u8; 3] = [255, 150, 150];
const COLOR_RARITY_PINK: [u8; 3] = [255, 150, 255];
const COLOR_RARITY_PURPLE: [u8; 3] = [210, 160, 255];
const COLOR_RARITY_LIME: [u8; 3] = [150, 255, 10];
const COLOR_RARITY_YELLOW: [u8; 3] = [255, 255, 10];
const COLOR_RARITY_CYAN: [u8; 3] = [5, 200, 255];
/// `Color.LightBlue` (`AchievementTagHandler.cs:15`): the achievement
/// snippet's fixed tint, `(173, 216, 230)`.
pub const COLOR_ACHIEVEMENT: [u8; 3] = [173, 216, 230];

/// `ItemRarity.GetColor` (`ItemRarity.cs:27-35`): the rarity palette with
/// the C# `new Color(mouseTextColor,...)` fallback — a rarity the table does
/// not carry (0 included) draws in the 190..255 breathing grey. `mouse` is
/// `Main.mouseTextColor`; the 0 derive-default sentinel reads as 255.
fn item_rarity_color(rarity: i32, mouse: u8) -> [u8; 3] {
    match rarity {
        -11 => COLOR_RARITY_AMBER,
        -1 => COLOR_RARITY_TRASH,
        1 => COLOR_RARITY_BLUE,
        2 => COLOR_RARITY_GREEN,
        3 => COLOR_RARITY_ORANGE,
        4 => COLOR_RARITY_RED,
        5 => COLOR_RARITY_PINK,
        6 => COLOR_RARITY_PURPLE,
        7 => COLOR_RARITY_LIME,
        8 => COLOR_RARITY_YELLOW,
        9 => COLOR_RARITY_CYAN,
        _ => {
            let m = if mouse == 0 { 255 } else { mouse };
            [m, m, m]
        }
    }
}

/// One parsed `TextSnippet` (`Terraria/UI/Chat/TextSnippet.cs`). The C# draw
/// walks `List<TextSnippet>` and paints `Color` per snippet; the port keeps
/// the same spans so `[c/HEX:…]`, `[a:…]`, `[i:…]`, `[n:…]` and `[g:…]`
/// stop leaking their markup into the log (K8-16/K8-17).
#[derive(Clone, Debug, PartialEq)]
pub enum ChatSnippetKind {
    /// A plain `TextSnippet` (`ChatManager.cs:108`, `:113`).
    Text,
    /// `AchievementTagHandler.AchievementSnippet` (`:15`) — clickable in C#
    /// (`OnClick`, `:20-27`); the port keeps the tint and text.
    Achievement,
    /// `ItemTagHandler.ItemSnippet` (`ItemTagHandler.cs:12-56`).
    Item,
    /// `GlyphTagHandler.GlyphSnippet` (`GlyphTagHandler.cs:64-145`): the glyph
    /// index (`_glyphIndex`) and the tag's `ForcedStyle` (`None` = -1 auto,
    /// `Some(0/1/2)` = `gx`/`gp`/`gn`, `:21-26`, `:38-43`, `:55-60`).
    Glyph { index: i32, style: Option<u8> },
}

/// A drawable snippet: the text the C# `TextSnippet.Text` carries, its
/// visible `Color`, and the source tag (`TextOriginal`) for the whole-tag
/// backspace rule (`Main.cs:20110-20111`).
#[derive(Clone, Debug, PartialEq)]
pub struct ChatSpan {
    pub text: String,
    pub color: [u8; 3],
    pub kind: ChatSnippetKind,
    /// `TextSnippet.DeleteWhole`: an item/glyph tag trims as a unit.
    pub delete_whole: bool,
    /// `TextSnippet.TextOriginal` — the raw `[tag:…]`.
    pub text_original: String,
    /// A08-0229 — the parsed `ItemTagHandler.ItemSnippet._item`
    /// (`ItemTagHandler.cs:13,29-33,46`): the `ItemSnippet` keeps the one
    /// `Item` built in `Parse` (with the `Item.Prefix` roll), and both
    /// `OnHover` and `UniqueDraw` read that same instance. Only `Item` spans
    /// carry it; hover/icon use it instead of an RNG-less re-parse.
    pub(crate) item: Option<crate::item::ItemSlot>,
}

impl ChatSpan {
    fn plain(text: impl Into<String>, color: [u8; 3]) -> Self {
        let text = text.into();
        Self {
            text_original: text.clone(),
            text,
            color,
            kind: ChatSnippetKind::Text,
            delete_whole: false,
            item: None,
        }
    }

    /// A plain `TextSnippet` whose `TextOriginal` is the whole regex match:
    /// `ChatManager.ParseMessage` (`ChatManager.cs:105-106`) overwrites
    /// `TextOriginal` after every handler `Parse`, including the plain
    /// fallback a failed item/glyph parse returns.
    fn plain_with_original(text: impl Into<String>, color: [u8; 3], original: &str) -> Self {
        let mut span = Self::plain(text, color);
        span.text_original = original.to_string();
        span
    }

    /// `ConvertNormalSnippets` (`ChatManager.cs:46-56`) + `PlainSnippet.GetVisibleColor`
    /// (`PlainTagHandler.cs:20-23`): a `[c/HEX:…]` / `[color/HEX:…]` snippet is a
    /// `PlainSnippet` carrying its own `Color(r,g,b)` with A = 255
    /// (`ColorTagHandler.cs:16`), while plain/name/unknown runs keep the message's
    /// base colour (whose alpha is the caller's). A08-0367.
    pub fn has_opaque_color(&self) -> bool {
        if self.kind != ChatSnippetKind::Text {
            return false;
        }
        let chars: Vec<char> = self.text_original.chars().collect();
        matches!(
            find_tag(&chars, 0),
            Some(m) if m.start == 0
                && m.end + 1 == chars.len()
                && (m.tag.eq_ignore_ascii_case("c") || m.tag.eq_ignore_ascii_case("color"))
        )
    }
}

/// One `[tag/options:text]` match (`ChatManager.Regexes.Format`,
/// `ChatManager.cs:25`): the tag name, the optional `/options` group, the
/// captured text and the index of the closing `]`.
struct ChatTagMatch {
    tag: String,
    options: String,
    text: String,
    /// The `[` index.
    start: usize,
    /// The closing `]` index.
    end: usize,
}

/// The `ChatManager.Regexes.Format` scan:
/// `(?<!\\)\[(?<tag>[a-zA-Z]{1,10})(\/(?<options>[^:]+))?:(?<text>.+?)(?<!\\)\]`
/// with `Singleline` (`ChatManager.cs:25`). Returns the first leftmost match
/// at/after `from`.
fn find_tag(chars: &[char], from: usize) -> Option<ChatTagMatch> {
    let mut i = from;
    while i < chars.len() {
        if chars[i] != '[' || (i > 0 && chars[i - 1] == '\\') {
            i += 1;
            continue;
        }
        let mut j = i + 1;
        let tag_start = j;
        while j < chars.len() && chars[j].is_ascii_alphabetic() && j - tag_start < 10 {
            j += 1;
        }
        if j == tag_start {
            i += 1;
            continue;
        }
        let tag: String = chars[tag_start..j].iter().collect();
        let mut options = String::new();
        let mut k = j;
        if k < chars.len() && chars[k] == '/' {
            let opt_start = k + 1;
            k = opt_start;
            while k < chars.len() && chars[k] != ':' {
                k += 1;
            }
            // `[^:]+` needs at least one character.
            if k == opt_start || k >= chars.len() {
                i += 1;
                continue;
            }
            options = chars[opt_start..k].iter().collect();
        }
        if k >= chars.len() || chars[k] != ':' {
            i += 1;
            continue;
        }
        let text_start = k + 1;
        // `(?<text>.+?)` needs at least one character and ends at the first
        // unescaped `]`.
        let mut m = text_start + 1;
        while m < chars.len() {
            if chars[m] == ']' && chars[m - 1] != '\\' {
                let text: String = chars[text_start..m].iter().collect();
                return Some(ChatTagMatch {
                    tag,
                    options,
                    // `ChatManager.cs:98`: `text2.Replace("\\]", "]")`.
                    text: text.replace("\\]", "]"),
                    start: i,
                    end: m,
                });
            }
            m += 1;
        }
        i += 1;
    }
    None
}

/// `int.TryParse(options, NumberStyles.AllowHexSpecifier, InvariantCulture)`
/// (`ColorTagHandler.cs:12-20`): a bare hex integer, no `0x`, no sign.
fn parse_hex_rgb(options: &str) -> Option<[u8; 3]> {
    if options.is_empty() || !options.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(options, 16).ok()?;
    Some([
        ((value >> 16) & 0xFF) as u8,
        ((value >> 8) & 0xFF) as u8,
        (value & 0xFF) as u8,
    ])
}

/// `int.TryParse(text, out result)` with the invariant `NumberStyles.Integer`
/// (`ItemTagHandler.cs:57/80/88`, `GlyphTagHandler.cs:158`): optional
/// leading/trailing whitespace, one optional sign, decimal digits, 32-bit
/// range. Rust's `FromStr` rejects the whitespace and the negative glyph
/// index, so the tag parsers need this shape.
fn try_parse_int(text: &str) -> Option<i32> {
    // A08-0225 — `int.TryParse` (`NumberStyles.Integer`) trims only the ASCII
    // `Number.IsWhite` set (space, TAB, LF, VT, FF, CR), never NBSP / U+2000…
    // U+3000 (`ItemTagHandler.cs:57`).
    let t = text.trim_matches(|c: char| matches!(c, ' ' | '\t' | '\n' | '\x0b' | '\x0c' | '\r'));
    let (negative, digits) = match t.as_bytes().first().copied() {
        Some(b'-') => (true, &t[1..]),
        Some(b'+') => (false, &t[1..]),
        _ => (false, t),
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let magnitude: i64 = digits.parse().ok()?;
    let signed = if negative { -magnitude } else { magnitude };
    (i32::MIN as i64..=i32::MAX as i64)
        .contains(&signed)
        .then_some(signed as i32)
}

/// `ItemTagHandler.ITagHandler.Parse`'s item construction
/// (`ItemTagHandler.cs:54-97`): the `int.TryParse` id (rejected when it does
/// not resolve to an item — `if (item.type <= 0) return new TextSnippet(text)`,
/// `:61-64`), then the comma-split options: `s`/`x` stack clamped to
/// `1..=maxStack` (`:77-84`), `p` prefix clamped to `0..=PrefixID.Count`
/// (`:86-93`). An unparsable option is skipped, never fatal. Shared by
/// [`item_span`] and [`item_from_tag`] so the snippet and its hover item
/// (`ItemSnippet.OnHover`, `:29-33`) come from the same `Parse` result.
/// [`item_span`]'s `ItemTagHandler.Parse` construction carrying the live
/// `Main.rand` stream (`rng = Some`), so the `[i/pN:…]` option runs the exact
/// `Item.Prefix` roll (`Item.cs:498-613`, including the rejected-prefix
/// `Next(4)` + `RollAPrefix` retry); `None` is the RNG-less gate for
/// measurement / hover re-parses that must not consume the stream
/// (`prefix::explicit_prefix_live`).
///
/// A08-0227 — returns the slot plus the item's accumulated
/// `prefix::PrefixedStats` (the C# mutates one `Item` instance across
/// repeated `p` options, `ItemTagHandler.cs:88-91`, `Item.cs:571-611`).
fn parse_item_slot_with<'p, 'h>(
    text: &str,
    options: &str,
    mut rng: Option<&'p mut (dyn crate::prefix::PrefixRandom + 'h)>,
) -> Option<(crate::item::ItemSlot, crate::prefix::PrefixedStats)> {
    let id = try_parse_int(text)?;
    // `Item.SetDefaults(result)` (`ItemTagHandler.cs:59`): a negative id goes
    // through `Item.netDefaults` (`Item.cs:1206-1362`), which remaps the legacy
    // -1..-48 ids to their modern ids (-1 -> 3521, -19 -> 3764, -48 -> 3480).
    // Any other non-positive id leaves the fresh air item (`type == 0`) and is
    // rejected (`:61-64`).
    let id = match id {
        -48..=-25 => (3528 + id) as u16,
        -24..=-19 => (3745 - id) as u16,
        -18..=-1 => (3522 + id) as u16,
        1..=65535 => id as u16,
        _ => return None,
    };
    // A08-0059 — `Item.SetDefaults(result)`'s epilogue (`Item.cs:41112-41115`):
    // an `ItemID.Sets.Deprecated` id `TurnToAir()`s (`item.type` becomes 0), so
    // `ItemTagHandler.Parse` returns the plain `TextSnippet(text)` (`:61-64`) —
    // the id stays literal text, never a `[None]` icon. `net_default` takes an
    // i16; ids past its range are past `ItemID.Count` and clamp to air too.
    let id = if id <= i16::MAX as u16 {
        crate::registry::net_default(id as i16)
    } else {
        0
    };
    if id == 0 {
        return None;
    }
    // A10-0017 — `Item.SetDefaults` resolves the variant-layered row
    // (`registry::item`), not the base content-sample table.
    let def = crate::registry::get(id)?;
    let mut stats = crate::prefix::prefixed_stats_of(def, 0);
    let mut count = 1u32;
    let mut prefix = 0u16;
    for part in options.split(',') {
        if part.is_empty() {
            continue;
        }
        // `array[i][0]` + `array[i].Substring(1)` (`ItemTagHandler.cs:75-94`):
        // the split is one CHARACTER, not one byte. A multi-byte first char
        // (`[i/é:2]`) made `split_at(1)` panic on a non-char-boundary.
        let mut chars = part.chars();
        let Some(kind) = chars.next() else {
            continue;
        };
        let value = chars.as_str();
        match kind {
            's' | 'x' => {
                if let Some(v) = try_parse_int(value) {
                    // `Utils.Clamp(result3, 1, item.maxStack)` (`:85-88`).
                    count = (v as i64).clamp(1, def.max_stack.max(1) as i64) as u32;
                }
            }
            'p' => {
                if let Some(v) = try_parse_int(value) {
                    // `Utils.Clamp(result2, 0, PrefixID.Count)` (`:95-98`) cast
                    // to the byte `item.Prefix((byte)...)` receives
                    // (`ItemTagHandler.cs:90`); `PrefixID.Count` is 98.
                    let want =
                        (v as i64).clamp(0, crate::prefix_id::PREFIX_COUNT as i64) as u16;
                    // `Item.Prefix((byte)want)` (`Item.cs:498-613`): `Prefix(0)`
                    // returns false without touching the item (`:505-508`); a
                    // non-prefixable kind (`CanHavePrefixes` false, e.g. Dirt
                    // Block 2) keeps prefix 0 without a draw; a prefix whose
                    // rounded stat change is invisible on the LIVE stats
                    // (`TryGetPrefixStatMultipliersForItem` false, `:558-562`)
                    // sets `rolledPrefix = -1` and rerolls through `Next(4)` /
                    // `RollAPrefix` (`:538-549`, `:1134-1143`) on `Main.rand`
                    // (`prefix::roll_prefix_live` is that loop); repeated `p`
                    // options compound on the item's live stats (A08-0227).
                    if want != 0 {
                        if let Some(r) = rng.as_deref_mut() {
                            prefix = crate::prefix::roll_prefix_live(
                                id,
                                i32::from(want),
                                &mut stats,
                                r,
                            );
                        } else {
                            let resolved =
                                crate::prefix::explicit_prefix_live(id, want, &mut stats);
                            if resolved != 0 {
                                prefix = resolved;
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
    let mut item = crate::item::EMPTY_SLOT;
    item.kind = id;
    item.count = count;
    item.prefix = prefix;
    Some((item, stats))
}

/// `ItemTagHandler.ITagHandler.Parse` (`ItemTagHandler.cs:54-98`): the id
/// resolves through [`parse_item_slot_with`]; the `ItemSnippet` ctor (`:18-30`)
/// renders `[AffixName]`, `(stack)` when > 1, with the post-prefix rarity.
fn item_span<'p, 'h>(
    text: &str,
    options: &str,
    original: &str,
    mouse_text_color: u8,
    rng: Option<&'p mut (dyn crate::prefix::PrefixRandom + 'h)>,
) -> ChatSpan {
    let Some((item, stats)) = parse_item_slot_with(text, options, rng) else {
        return ChatSpan::plain_with_original(text, [255, 255, 255], original);
    };
    // `ItemSnippet` ctor (`:18-30`): `[AffixName]`, `(stack)` when > 1.
    let name = crate::lang::prefixed_item_name(item.kind, item.prefix);
    let text = if item.count > 1 {
        format!("[{name} ({})]", item.count)
    } else {
        format!("[{name}]")
    };
    // `ItemSnippet` reads `item.rare` AFTER `Item.Prefix` applied the stat
    // shifts (`Item.cs:587-613`): the rarity multiplier moves the colour
    // (compounded across repeated `p` options, A08-0227).
    let rare = stats.rare;
    ChatSpan {
        text,
        color: item_rarity_color(rare, mouse_text_color),
        kind: ChatSnippetKind::Item,
        delete_whole: true,
        text_original: original.to_string(),
        item: Some(item),
    }
}

/// `GlyphTagHandler.Parse` (`GlyphTagHandler.cs:267-278`) / the gx/gp/gn
/// variants (`:15-61`): a numeric glyph index below 26 becomes a
/// `GlyphSnippet` whose `Text` is the canonical `[g:N]`/`[gx:N]`/`[gp:N]`/
/// `[gn:N]` and whose `ForcedStyle` is carried as `style`; any other text is
/// the plain `TextSnippet(text)` fallback. `int.TryParse` accepts a negative
/// index (`:269` rejects only `>= 26`). The draw is
/// `ui::draw_chat_glyph` over `Lookups::ui_glyph_sheet`
/// (`TextureAssets.TextGlyph[0]` = `Images/UI/Glyphs_0`, `AssetInitializer.cs:586`).
fn glyph_span(text: &str, original: &str, style: Option<u8>, tag: &str) -> ChatSpan {
    if let Some(v) = try_parse_int(text) {
        if v < 26 {
            return ChatSpan {
                text: format!("[{tag}:{v}]"),
                color: [255, 255, 255],
                kind: ChatSnippetKind::Glyph { index: v, style },
                delete_whole: true,
                text_original: original.to_string(),
                item: None,
            };
        }
    }
    ChatSpan::plain_with_original(text, [255, 255, 255], original)
}

/// `ChatManager.MayNeedParsing` (`ChatManager.cs:77-84`): a CR or any
/// `Regexes.Format` tag match selects the `ParseMessage` path.
pub(crate) fn may_need_parsing(text: &str) -> bool {
    if text.contains('\r') {
        return true;
    }
    let chars: Vec<char> = text.chars().collect();
    find_tag(&chars, 0).is_some()
}

/// `ChatManager.ParseMessage` (`ChatManager.cs:84-116`): walk the markup and
/// emit `TextSnippet`-equivalent spans. The handlers registered by
/// `ChatInitializer.Load` (`:11-18`) are `c/color`, `i/item`, `n/name`,
/// `a/achievement`, `g/glyph` (+ `gx`/`gp`/`gn`).
pub fn parse_message(text: &str, base_color: [u8; 3]) -> Vec<ChatSpan> {
    parse_message_with(text, base_color, 255)
}

/// [`parse_message`] carrying the live `Main.rand` stream: the `[i/pN:…]`
/// `Item.Prefix` reroll (`Item.cs:538-568`) draws on `rng`, exactly like
/// `ChatManager.ParseMessage` → `ItemTagHandler.Parse` → `item.Prefix`.
pub(crate) fn parse_message_rng(
    text: &str,
    base_color: [u8; 3],
    rng: &mut dyn crate::prefix::PrefixRandom,
) -> Vec<ChatSpan> {
    parse_message_core(text, base_color, 255, Some(rng))
}

/// [`parse_message`] with `Main.mouseTextColor` for the rarity fallback
/// (`ItemRarity.GetColor`, `ItemRarity.cs:29`). The measurement-only callers
/// pass the 255 default; the log append passes the live pulse.
fn parse_message_with(text: &str, base_color: [u8; 3], mouse_text_color: u8) -> Vec<ChatSpan> {
    parse_message_core(text, base_color, mouse_text_color, None)
}

/// [`parse_message_with`] over the live `Main.rand` stream.
fn parse_message_with_rng(
    text: &str,
    base_color: [u8; 3],
    mouse_text_color: u8,
    rng: &mut dyn crate::prefix::PrefixRandom,
) -> Vec<ChatSpan> {
    parse_message_core(text, base_color, mouse_text_color, Some(rng))
}

fn parse_message_core<'p, 'h>(
    text: &str,
    base_color: [u8; 3],
    mouse_text_color: u8,
    mut rng: Option<&'p mut (dyn crate::prefix::PrefixRandom + 'h)>,
) -> Vec<ChatSpan> {
    // `text = text.Replace("\r", "")` (`:86`).
    let text: String = text.chars().filter(|&c| c != '\r').collect();
    let chars: Vec<char> = text.chars().collect();
    let mut spans = Vec::new();
    let mut cursor = 0usize;
    while let Some(m) = find_tag(&chars, cursor) {
        // `if (item.Index > num)` (`ChatManager.cs:92-95`): the plain run
        // before the tag keeps the base colour.
        if m.start > cursor {
            let plain: String = chars[cursor..m.start].iter().collect();
            spans.push(ChatSpan::plain(plain, base_color));
        }
        let original: String = chars[m.start..=m.end].iter().collect();
        let span = match m.tag.to_ascii_lowercase().as_str() {
            "c" | "color" => {
                // `ColorTagHandler.Parse` (`:9-19`): a failed hex parse keeps
                // the default White `TextSnippet(text)`.
                let mut span = ChatSpan::plain(m.text.clone(), [255, 255, 255]);
                span.color = parse_hex_rgb(&m.options).unwrap_or([255, 255, 255]);
                span.text_original = original.clone();
                span
            }
            "n" | "name" => {
                // `NameTagHandler.Parse` (`:7-11`).
                let name = m.text.replace("\\[", "[").replace("\\]", "]");
                let mut span = ChatSpan::plain(format!("<{name}>"), base_color);
                span.text_original = original.clone();
                span
            }
            "a" | "achievement" => {
                // `AchievementTagHandler.Parse` (`:28-35`): known ->
                // `FriendlyName.Value` LightBlue; unknown -> `TextSnippet(text)`
                // (the default White, NOT the base colour). Existence is
                // `Main.Achievements.GetAchievement(text)` — the 137
                // registered rows, not the orphan `Achievements.*_Name`
                // localisation rows.
                let key = crate::ui::achievements::name_key(&m.text);
                let friendly = crate::lang::text(&key);
                if !crate::achievements_data::ROWS
                    .iter()
                    .any(|r| r.name == m.text.as_str())
                {
                    ChatSpan::plain_with_original(m.text.clone(), [255, 255, 255], &original)
                } else {
                    ChatSpan {
                        text: friendly,
                        color: COLOR_ACHIEVEMENT,
                        kind: ChatSnippetKind::Achievement,
                        delete_whole: false,
                        text_original: original.clone(),
                        item: None,
                    }
                }
            }
            "i" | "item" => {
                item_span(&m.text, &m.options, &original, mouse_text_color, rng.as_deref_mut())
            }
            "g" | "glyph" => glyph_span(&m.text, &original, None, "g"),
            "gx" => glyph_span(&m.text, &original, Some(0), "gx"),
            "gp" => glyph_span(&m.text, &original, Some(1), "gp"),
            "gn" => glyph_span(&m.text, &original, Some(2), "gn"),
            // `ChatManager.cs:106-109`: an unregistered tag keeps the text,
            // in the message's base colour.
            _ => ChatSpan::plain(m.text.clone(), base_color),
        };
        spans.push(span);
        // `num = item.Index + item.Length` (`:96`).
        cursor = m.end + 1;
    }
    if cursor < chars.len() {
        let plain: String = chars[cursor..].iter().collect();
        spans.push(ChatSpan::plain(plain, base_color));
    }
    spans
}

/// `ChatManager.GetStringSize`'s per-snippet width (`ChatManager.cs:118-128`,
/// used by the input trim at `Main.cs:18341` and `AddChatText`): an item
/// `[i:…]` is the `UniqueDraw` icon box `32 * 0.75 = 24` px
/// (`ItemTagHandler.cs:41-49`), a glyph is `26 * scale`
/// (`GlyphTagHandler.cs:132`), and every other snippet measures its text.
fn measured_snippet_width(text: &str, measure: &impl Fn(&str) -> f32) -> f32 {
    parse_message(text, [255, 255, 255])
        .iter()
        .map(|span| match span.kind {
            ChatSnippetKind::Item => 24.0,
            ChatSnippetKind::Glyph { .. } => 26.0,
            _ => measure(&span.text),
        })
        .sum()
}

/// `ItemTagHandler.GenerateTag` (`ItemTagHandler.cs:100-115`): `[i/p{prefix},
/// s{stack}:{type}]` with the leading separators (`/p`, `/s`) only until the
/// first optional part is present (`[i/s5:2]`, `[i/p3,s5:2]`).
pub fn item_tag(kind: u16, prefix: u16, stack: u32) -> String {
    let mut text = String::from("[i");
    let mut flag = false;
    if prefix != 0 {
        text.push_str(if flag { ",p" } else { "/p" });
        text.push_str(&prefix.to_string());
        flag = true;
    }
    if stack != 1 {
        text.push_str(if flag { ",s" } else { "/s" });
        text.push_str(&stack.to_string());
        flag = true;
    }
    text.push(':');
    text.push_str(&kind.to_string());
    text.push(']');
    text
}

/// `ItemTagHandler.Parse`'s item half (`ItemTagHandler.cs:54-98`) over the
/// raw `TextSnippet.TextOriginal` tag: the item the snippet's
/// `ItemSnippet.OnHover` puts in `Main.HoverItem` (`:29-33`). The tag is
/// read through the same `ChatManager.Regexes.Format` scan as
/// [`parse_message`] (`ChatManager.cs:21`), and the name is the registered
/// `i`/`item` pair, case-insensitive (`ChatInitializer.cs:12` registers
/// both, `ChatManager.GetHandler` `:67-75` lowercases). The options run
/// through the shared [`parse_item_slot_with`], so the `x` stack alias, the
/// skipped bad option and the clamps match `Parse` (`:66-96`).
pub(crate) fn item_from_tag(tag: &str) -> Option<crate::item::ItemSlot> {
    item_from_tag_with_rng(tag, None)
}

/// [`item_from_tag`] carrying the live stream (the same `Item.Prefix` reroll
/// as [`parse_message_rng`]).
pub(crate) fn item_from_tag_rng(
    tag: &str,
    rng: &mut dyn crate::prefix::PrefixRandom,
) -> Option<crate::item::ItemSlot> {
    item_from_tag_with_rng(tag, Some(rng))
}

fn item_from_tag_with_rng(
    tag: &str,
    rng: Option<&mut dyn crate::prefix::PrefixRandom>,
) -> Option<crate::item::ItemSlot> {
    let chars: Vec<char> = tag.chars().collect();
    let m = find_tag(&chars, 0)?;
    // The span's `TextOriginal` is the whole match (`ChatManager.cs:106`).
    if m.start != 0 || m.end + 1 != chars.len() {
        return None;
    }
    if !m.tag.eq_ignore_ascii_case("i") && !m.tag.eq_ignore_ascii_case("item") {
        return None;
    }
    parse_item_slot_with(&m.text, &m.options, rng).map(|(slot, _)| slot)
}

/// The achievement name carried by an `[a:NAME]` / `[achievement:NAME]`
/// snippet, for the click's `OpenAchievementsAndGoto`
/// (`AchievementTagHandler.cs:21-25`). `AchievementSnippet` stores the
/// resolved `Achievement` object, not the tag spelling, so the click works
/// for every registered spelling: `ChatInitializer.cs:14` registers `a` and
/// `achievement`, `ChatManager.GetHandler` (`ChatManager.cs:67-75`)
/// lowercases the tag, and `AchievementTagHandler.Parse` (`:28-35`) ignores
/// the `/options` group (`ChatManager.cs:21`). The `text` group is non-empty
/// (`.+?`), so an empty name is not a tag.
pub fn achievement_from_tag(tag: &str) -> Option<&str> {
    let inner = tag.strip_prefix('[')?.strip_suffix(']')?;
    let (head, text) = inner.split_once(':')?;
    let name = head.split_once('/').map_or(head, |(name, _)| name);
    if !name.eq_ignore_ascii_case("a") && !name.eq_ignore_ascii_case("achievement") {
        return None;
    }
    if text.is_empty() {
        return None;
    }
    Some(text)
}

/// `Main.GetInputText`'s Backspace trim (`Main.cs:20108-20112`): parse the
/// live line as `ChatManager.ParseMessage` does and, when the last snippet
/// carries `TextSnippet.DeleteWhole` (the item `[i:…]` / glyph `[g:…]` tags —
/// `ItemTagHandler.cs:26`, `GlyphTagHandler.cs:24-58`), drop that whole
/// `TextOriginal`; otherwise trim one character
/// (`Utils.TrimLastCharacter`). The C# applies this on the press edge and on
/// every repeat fire. L3-20.
pub fn delete_last_token(text: &mut String) {
    if text.is_empty() {
        return;
    }
    let spans = parse_message(text, [255, 255, 255]);
    let whole = spans
        .last()
        .filter(|span| span.delete_whole)
        .map(|span| span.text_original.chars().count());
    match whole {
        Some(n) if n > 0 && n <= text.chars().count() => {
            let keep = text.chars().count() - n;
            *text = text.chars().take(keep).collect();
        }
        _ => *text = crate::ui::keyboard::trim_last_character(text),
    }
}

/// One `ChatMessageContainer` — the parsed snippet spans, their flat text,
/// and the wrapped rows (`Utils.WordwrapStringSmart(..., 10)`, whose
/// `LayoutSnippets` walk is `ChatManager.cs:130-177`).
#[derive(Clone, Debug, PartialEq)]
pub struct ChatLine {
    /// `ChatMessageContainer.OriginalText` (`ChatMessageContainer.cs:7`):
    /// the raw line including `[n:]`/`[i:]`/`[c:]` markup. The host relays
    /// this to clients (`ChatHelper.SendChatMessageFromClient`'s text
    /// module), so the receiver re-parses the same snippets.
    pub original: String,
    /// The text `ChatManager.ParseMessage` actually parsed at append — the
    /// C# `ChatMessageContainer.OriginalText` (`ChatMessageContainer.cs:9`)
    /// that `Refresh` re-parses on a `Main.ChatLineWidthLimit` change (`:70`,
    /// A08-0234). Differs from [`Self::original`] on the Say path, whose
    /// relay/wire form is bare (`ChatHelper.cs:84-88`) while the displayed
    /// line carries the `[n:name]` tag.
    parse_text: String,
    /// The visible text (markup resolved). Kept for the headless tests and
    /// the draw fallback.
    pub text: String,
    pub color: [u8; 3],
    /// `ChatMessageContainer._timeLeft` (`ChatMessageContainer.cs:19`):
    /// the corner-visibility countdown, armed to [`MESSAGE_SHOW_TIME`] on
    /// insertion and decremented once per game update by
    /// [`ChatMonitor::update`].
    pub time_left: u32,
    /// `ChatMessageContainer._parsedText` (`ChatMessageContainer.cs:13`)'s
    /// per-container `ChatManager.ParseMessage` result: the colour-coded
    /// snippets `[c/HEX:]`, `[a:]`, `[i:]`, `[n:]` and `[g:]` become.
    pub spans: Vec<ChatSpan>,
    /// The wrapped rows as flat text (the pre-snippet tests and the net
    /// relay read these). [`ChatMonitor::push_text`] fills them immediately
    /// with the C# `SetContents` → `Refresh` (`ChatMessageContainer.cs:
    /// 27-35`): at the fixed `_widthLimitInPixels` when it is not `-1`, else
    /// at the live `Main.ChatLineWidthLimit` once a draw has reported it.
    /// Before the first draw a `-1` container falls back to its flat text.
    lines: Vec<String>,
    /// The wrapped rows as spans — what the draw walks (`:83`).
    span_lines: Vec<Vec<ChatSpan>>,
    /// The cached drawn rows, rebuilt whenever the wrapped rows change so
    /// `visible_lines` can hand out borrowed rows with no per-frame clones.
    rows: Vec<ChatRow>,
    /// `ChatHelper.SendChatMessageToClient` vs `BroadcastChatMessage`
    /// (`ChatHelper.cs:15-65`): false for a targeted command's output (the
    /// host relay must not fan it out) — F10.
    pub broadcast: bool,
    /// The command output's `NetworkText` (`Localization/NetworkText.cs:6-90`)
    /// when the C# sends a keyed/formattable one (`RollCommand.cs:14`,
    /// `DeathCommand.cs:13-18`, `HelpCommand.cs:40-54`, ...). The host relay
    /// serializes it via `NetTextModule.SerializeServerMessage` →
    /// `NetworkText.Serialize` (`NetworkText.cs:65-82`); `None` means a
    /// literal line (`original` is the text).
    pub wire_text: Option<WireText>,
    /// `ChatMessageContainer._widthLimitInPixels` (`:17`): the width the
    /// rows were wrapped at; `i32::MIN` = still unprepared.
    wrap_width: i32,
    /// Whether the last wrap used the real `MouseText` font (`prepare_wrap`)
    /// or the append-time bitmap fallback. A message appended between two
    /// draws wraps immediately to keep `LineCount`/`total_lines` fresh, then
    /// re-wraps with the font on the next draw.
    prepared_with_font: bool,
    /// `ChatMessageContainer._widthLimitInPixels`'s fixed override (`-1` =
    /// follow the live `Main.ChatLineWidthLimit`). `NewTextMultiline`'s
    /// callers pass 460/other fixed widths (`Wiring.cs:1204/1215`,
    /// `MessageBuffer.cs:3755`); `OnWidthLimitChanged` invalidates only the
    /// `-1` containers (F7).
    width_limit: i32,
}

impl ChatLine {
    /// `ChatMessageContainer.CanBeShownWhenChatIsClosed`
    /// (`ChatMessageContainer.cs:23`): `_timeLeft > 0`.
    pub fn can_be_shown_when_chat_is_closed(&self) -> bool {
        self.time_left > 0
    }

    /// `ChatMessageContainer.LineCount` (`:21`): rows the container draws.
    pub fn line_count(&self) -> usize {
        if self.lines.is_empty() {
            1
        } else {
            self.lines.len()
        }
    }

    /// `ChatMessageContainer.GetSnippetWithInversedIndex` (`:54-58`):
    /// `_parsedText[LineCount - 1 - snippetIndex]` — index 0 is the **last**
    /// wrapped line (the bottom row of the container). The unprepared
    /// container falls back to its flat text.
    fn line_text(&self, row: usize) -> &str {
        self.lines
            .len()
            .checked_sub(1 + row)
            .and_then(|i| self.lines.get(i))
            .map(String::as_str)
            .unwrap_or(&self.text)
    }

    /// The span form of [`Self::line_text`] — `GetSnippetWithInversedIndex`
    /// returns `TextSnippet[]` (`ChatMessageContainer.cs:54-58`); the
    /// unprepared container falls back to the unwrapped span list.
    fn line_spans(&self, row: usize) -> &[ChatSpan] {
        self.span_lines
            .len()
            .checked_sub(1 + row)
            .and_then(|i| self.span_lines.get(i))
            .map(Vec::as_slice)
            .unwrap_or(&self.spans)
    }

    /// Rebuilds the cached inversey-indexed draw rows from `lines` /
    /// `span_lines` (called on construction and after every re-wrap).
    fn rebuild_rows(&mut self) {
        let rows: Vec<ChatRow> = (0..self.line_count())
            .map(|row| ChatRow {
                text: self.line_text(row).to_string(),
                color: self.color,
                spans: self.line_spans(row).to_vec(),
            })
            .collect();
        self.rows = rows;
    }
}

/// One drawn line of [`ChatMonitor::visible_lines`] — `RemadeChatMonitor.DrawChat`'s
/// `GetSnippetWithInversedIndex` arm (`RemadeChatMonitor.cs:76-97`).
#[derive(Clone, Debug, PartialEq)]
pub struct ChatRow {
    pub text: String,
    pub color: [u8; 3],
    /// The colour-coded snippets this row draws (`ChatManager.cs:239-244`).
    pub spans: Vec<ChatSpan>,
}

/// The [`ChatMonitor::visible_lines`] iterator: yields borrowed rows from the
/// containers' cached `rows` (no per-frame allocation or span cloning — the
/// C# `DrawChat` reads `GetSnippetWithInversedIndex`'s cached array directly).
pub struct VisibleLines<'a> {
    messages: &'a [ChatLine],
    drawing_player_chat: bool,
    container: usize,
    row_in_container: usize,
    shown: usize,
}

impl<'a> Iterator for VisibleLines<'a> {
    type Item = &'a ChatRow;

    fn next(&mut self) -> Option<&'a ChatRow> {
        if self.shown >= SHOW_COUNT {
            return None;
        }
        loop {
            let message = self.messages.get(self.container)?;
            if !(self.drawing_player_chat || message.can_be_shown_when_chat_is_closed()) {
                return None;
            }
            let count = message.line_count();
            if self.row_in_container >= count {
                self.container += 1;
                self.row_in_container = 0;
                continue;
            }
            let row = self.row_in_container;
            self.row_in_container += 1;
            self.shown += 1;
            return Some(&message.rows[row]);
        }
    }
}

/// `ChatManager.LayoutSnippets` (`ChatManager.cs:132-179`) over the chat
/// path: plain snippets flow through `CreateWrappedText` at the live pen X,
/// while item (`ItemTagHandler.cs:35-51`, 24 px) and glyph
/// (`GlyphTagHandler.cs:95-104`, 26 px) snippets are atomic `UniqueDraw`
/// boxes, and `Utils.WordwrapStringSmart` (`Utils.cs:840-858`) groups the
/// positioned snippets into at most `max_lines` rows. Shared with the
/// `UIText.InternalSetText` callers (`resource_pack_info`).
pub(crate) fn layout_snippets(
    font: Option<&crate::assets::UiFont>,
    spans: &[ChatSpan],
    max_width: f32,
    max_lines: usize,
    culture: tr_core::localization::GameCulture,
) -> Vec<Vec<ChatSpan>> {
    // `ChatManager.LayoutSnippets` (`ChatManager.cs:130-179`) yields
    // `(line, pos)` positioned snippets; `Utils.WordwrapStringSmart`
    // (`Utils.cs:854-868`) materializes a row lazily the first time a snippet
    // lands on `item.Line >= rows.len()`, capping at `max_lines`. `line`
    // therefore advances on every '\n' (`pos.X = 0`, `ChatManager.cs:170-173`)
    // without creating a row: a trailing '\n' leaves no empty tail row, and
    // the next span starts on the following line (c0535).
    let mut rows: Vec<Vec<ChatSpan>> = vec![Vec::new()];
    let mut line = 0usize;
    let mut x = 0.0f32;
    let push_on_line = |rows: &mut Vec<Vec<ChatSpan>>, line: usize, piece: ChatSpan| -> bool {
        while line >= rows.len() {
            if rows.len() == max_lines {
                return false;
            }
            rows.push(Vec::new());
        }
        rows[line].push(piece);
        true
    };
    for span in spans {
        // `ItemTagHandler.ItemSnippet.UniqueDraw` returns a 24 px box
        // (`32 * 0.75`, `ItemTagHandler.cs:41-49`) and the glyph snippet a
        // 26 px one (`GlyphTagHandler.cs:95-104`): `ChatManager.LayoutSnippets`
        // (`ChatManager.cs:140-149`) lays both out as atomic `UniqueDraw`
        // boxes and wraps the whole box when `pos.X + size.X > maxWidth`, so
        // the item icon never flows through `CreateWrappedText` at its
        // `[AffixName]` text width.
        let atomic = match &span.kind {
            ChatSnippetKind::Item => Some(24.0f32),
            ChatSnippetKind::Glyph { .. } => Some(26.0f32),
            _ => None,
        };
        if let Some(size) = atomic {
            // `maxWidth >= 0f` (`ChatManager.cs:142`): 0 is a real limit
            // (each box wraps), only negative is the no-wrap sentinel.
            if max_width >= 0.0 && x + size > max_width {
                // `pos.X = 0f; pos.Y += …; line++` (`ChatManager.cs:142-147`).
                line += 1;
                x = 0.0;
            }
            if !push_on_line(&mut rows, line, span.clone()) {
                return rows;
            }
            x += size;
            continue;
        }
        let mut rest = span.text.clone();
        loop {
            // `CreateWrappedText(snippet.Text, scale.X, maxWidth, pos.X, ...)`
            // (`ChatManager.cs:153`): `WordwrapStringSmart` (`Utils.cs:859`)
            // calls `LayoutSnippets` at `Vector2.One`, so scale.X = 1; the live
            // pen X is the builder's `firstLineOffset` and the wrap limit
            // stays the full maxWidth; later lines re-enter at x = 0.
            let wrapped = crate::ui::text_wrap::create_wrapped_text_offset(
                font, &rest, 1.0, max_width, x, culture,
            );
            if let Some((head, tail)) = wrapped.split_once('\n') {
                if !head.is_empty() {
                    let mut piece = span.clone();
                    piece.text = head.to_string();
                    if !push_on_line(&mut rows, line, piece) {
                        return rows;
                    }
                    x += crate::ui::text_wrap::measure_string(font, head).0;
                }
                // `pos.X = 0f; pos.Y += …; line++; num = sep + 1` (`:170-173`):
                // the newline always advances the line, even when the tail is
                // empty; the row is materialized only when a span lands on it.
                line += 1;
                x = 0.0;
                rest = tail.to_string();
                if rest.is_empty() {
                    break;
                }
            } else {
                if !wrapped.is_empty() {
                    let mut piece = span.clone();
                    piece.text = wrapped.clone();
                    if !push_on_line(&mut rows, line, piece) {
                        return rows;
                    }
                    x += crate::ui::text_wrap::measure_string(font, &wrapped).0;
                }
                break;
            }
        }
    }
    rows
}

/// A `NetworkText` (`Localization/NetworkText.cs:6-90`) carried on a
/// [`ChatLine`] when a chat command produced one. `NetworkText.Serialize`
/// writes the mode byte (0 Literal / 1 Formattable / 2 LocalizationKey), the
/// text, and — for modes 1/2 — the substitution count byte and each
/// substitution recursively (`NetworkText.cs:65-82`). The host relay emits
/// this for the `NetTextModule` reply (`NetTextModule.cs:24-31`) instead of a
/// literal, so each client resolves keys in its own culture.
#[derive(Clone, Debug, PartialEq)]
pub enum WireText {
    /// `Mode.Literal` (0) — `NetworkText.FromLiteral` (`:52-55`).
    Literal(String),
    /// `Mode.Formattable` (1) — `NetworkText.FromFormattable` (`:44-50`).
    Formattable { template: String, subs: Vec<WireText> },
    /// `Mode.LocalizationKey` (2) — `NetworkText.FromKey` (`:57-63`).
    Key { key: String, subs: Vec<WireText> },
}

impl WireText {
    /// `NetworkText.FromLiteral` (`:52-55`).
    pub fn literal(s: impl Into<String>) -> Self {
        Self::Literal(s.into())
    }
    /// `NetworkText.FromKey(key, substitutions)` (`:57-63`); non-NetworkText
    /// substitutions become literals via `ToString()` (`:29-42`).
    pub fn key(key: &str, subs: Vec<WireText>) -> Self {
        Self::Key {
            key: key.to_string(),
            subs,
        }
    }
    /// `NetworkText.FromFormattable(text, substitutions)` (`:44-50`).
    pub fn formattable(template: &str, subs: Vec<WireText>) -> Self {
        Self::Formattable {
            template: template.to_string(),
            subs,
        }
    }
    /// `NetworkText.ToString()` (`:132-177`): the resolved display text.
    pub fn resolve(&self) -> String {
        match self {
            Self::Literal(s) => s.clone(),
            Self::Formattable { template, subs } => tr_core::localization::format_net_strict(
                template,
                &subs.iter().map(WireText::resolve).collect::<Vec<_>>(),
            )
            .unwrap_or_default(),
            // A08-0230 — `Mode.LocalizationKey` is inside the same
            // `NetworkText.ToString()` try: a malformed placeholder makes
            // `string.Format` throw `FormatException` and the catch returns
            // the empty literal (`NetworkText.cs:146-176`).
            Self::Key { key, subs } => crate::lang::text_args_strict(
                key,
                &subs.iter().map(WireText::resolve).collect::<Vec<_>>(),
            )
            .unwrap_or_default(),
        }
    }
    /// `NetworkText.Serialize` (`NetworkText.cs:65-82`).
    pub fn write_to(&self, w: crate::net::NetWriter) -> crate::net::NetWriter {
        match self {
            Self::Literal(s) => w.u8(0).str(s),
            Self::Formattable { template, subs } => {
                let w = w.u8(1).str(template).u8(subs.len() as u8);
                // A08-0231 — `SerializeSubstitutionList` writes the count
                // byte `(byte)Length` and serializes only `Length & 0xFF`
                // substitutions (`NetworkText.cs:72-82`).
                subs.iter()
                    .take(usize::from(subs.len() as u8))
                    .fold(w, |w, s| s.write_to(w))
            }
            Self::Key { key, subs } => {
                let w = w.u8(2).str(key).u8(subs.len() as u8);
                subs.iter()
                    .take(usize::from(subs.len() as u8))
                    .fold(w, |w, s| s.write_to(w))
            }
        }
    }
}

/// The chat state: the monitor log plus the open-input pair
/// (`Main.drawingPlayerChat`/`Main.chatText`).
#[derive(Default)]
pub struct ChatMonitor {
    /// Newest first (`_messages.Insert(0, ...)`, `RemadeChatMonitor.cs:44`).
    pub messages: Vec<ChatLine>,
    /// `Main.drawingPlayerChat`.
    pub open: bool,
    /// `Main.chatText`.
    pub text: String,
    /// The input changed since the last `DoUpdate_HandleChat` trim pass
    /// (`Main.cs:18338-18346` trims only inside `if (text != Main.chatText)`).
    /// The draw's width trim gates on this and clears it (F13).
    pub text_dirty: bool,
    /// Live IME preedit (`Platform.Get<IImeService>().CompositionString`,
    /// `Main.cs:42063`), fed from winit `WindowEvent::Ime::Preedit`/`Commit`
    /// (`app/loop.rs`); the input draw appends it in
    /// `imeCompositionStringColor` after the parsed `chatText` (`:42064-42067`).
    /// It is the single platform composition string: the sign editor's
    /// `NPCChatPanel.cs:244-255` draw reads the same field.
    pub ime_composition: String,
    /// The window's `set_ime_allowed` latch (`app/loop.rs`): `true` while
    /// the open input has enabled winit IME delivery.
    pub ime_allowed: bool,
    /// `SetIMEPanelAnchor(new Vector2(88 + x, screenHeight - 36), 0)`
    /// (`Main.cs:42061-42062`) in logical pixels times the draw's `ui_scale`,
    /// recorded by `ui::draw_chat`; `app/loop.rs` maps it into the window's
    /// `set_ime_cursor_area`. `None` while the chat is closed.
    pub ime_anchor: Option<(f32, f32)>,
    /// `Main.mouseTextColor` (`Main.cs:18216-18223`, 190..=255) — the
    /// `ChatManager.WaveColor` pulse (`ChatManager.cs:37-42`,
    /// `TextSnippet.GetVisibleColor` `:41-48`). The App copies it before the
    /// draw; `0` is the live value before the first oscillator tick and
    /// renders transparent (`Color.Lerp(color, Black, 1)`), not a sentinel.
    pub wave_color: u8,
    /// `Main.HoverItem` set by a hovered `[i:…]` chat snippet
    /// (`ItemTagHandler.ItemSnippet.OnHover`, `ItemTagHandler.cs:29-33`).
    /// The HUD draw merges it into the tooltip hover chain (F4).
    pub(crate) hover_item: Option<crate::item::ItemSlot>,
    /// `RemadeChatMonitor._startChatLine` (`RemadeChatMonitor.cs:22`): the
    /// scrollback offset in **lines** from the newest one (a wrapped
    /// container contributes its `LineCount`, `:57-70`). `Main.DoUpdate_HandleChat`
    /// moves it with Up/Down (`Main.cs:18324-18334`) and zeroes it whenever the
    /// input closes (`:18314-18318`).
    pub start_line: usize,
    /// The Say path's overhead intent (`ChatHelper.DisplayMessage`'s
    /// author arm, `ChatHelper.cs:86-87`): `(bare text, color)` — the
    /// monitor line carries the name-tag prefix (`:88`), the overhead
    /// does not. The caller drains it into `Player.chat_overhead`
    /// (`app/loop.rs`); the port's single-player fold runs Say inside
    /// `send`, so the intent rides here (W4-d121).
    pub pending_overhead: Option<(String, [u8; 3])>,
    /// `RockPaperScissorsCommand.ProcessOutgoingMessage` (`:22-23`) /
    /// `EmojiCommand.ProcessOutgoingMessage` (`:80-81`): after the local
    /// `EmoteBubble.NewBubble(num, …, 360)` the C# runs
    /// `EmoteBubble.CheckForNPCsToReactToEmoteBubble(num, Main.LocalPlayer)`
    /// (`EmoteBubble.cs:114-129`), which arms nearby town NPCs' `ai[0..2]`,
    /// `facing` and `netUpdate`. The monitor has no NPC list, so — like
    /// [`Self::pending_overhead`] — it records the created bubble's emote id
    /// here for the frame loop to drain and run the reaction through the
    /// app's `check_npcs_react_to_emote` helper. `None` on every other
    /// command (cleared per pass, like the overhead intent).
    pub pending_npc_emote_react: Option<i32>,
    /// The active-player roster for the `ListPlayersCommand` (`:12-16`) and
    /// `AllDeathCommand`/`AllPVPDeathCommand` (`:12-25`) family:
    /// `(name, numberOfDeathsPVE, numberOfDeathsPVP)` in `Main.player` slot
    /// order. A local (single-player) send leaves it empty and those
    /// commands fall back to the sender's own line; the host relay fills it
    /// from the host player + `remote_players` before
    /// [`Self::execute_command_with_deaths`].
    pub command_roster: Vec<(String, i16, i16)>,
    /// Audit 4 c25349 — `NPCDamageTracker.RecentAttempts()` reports for the
    /// `/bossdamage` command (`BossDamageCommand.cs:11-25`), mirrored by the
    /// App before the local dispatch (`app/loop.rs`): one finished-attempt
    /// report string per entry, already rendered in `ChatColors.World`.
    pub boss_damage_reports: Vec<String>,
    /// `Main.netMode` for the local command dispatch — `PartyChatCommand`
    /// (`:15`) gates its no-team error on `team == 0 || Main.netMode == 0`.
    /// The App mirrors its `crate::app::NetRole` before a local submit
    /// (`Off` → 0, `Client` → 1, `Host` → 2); the derive default is the
    /// single-player 0.
    pub net_mode: u8,
    /// W4-g23 — `Main.NewText`/`NewTextMultiline`'s `PlaySound(12)` tails
    /// (`Main.cs:64635`/`:64641`): one legacy id per append, drained by the
    /// App once per frame (`ChatMonitor` has no `Audio` — the pure monitor
    /// records the cue, the frame loop plays it). The C# plays inline at
    /// the append; the port's drain preserves the per-line count and order.
    pending_cues: Vec<u32>,
    /// The last live width limit seen by [`Self::prepare_wrap`] (the draw
    /// computes `Main.ChatLineWidthLimit`). A `-1` message appended after the
    /// first draw wraps immediately at this width (`ChatMessageContainer.
    /// SetContents` → `Refresh`, `ChatMessageContainer.cs:27-35`) so the
    /// same tick's `total_lines`/offset clamp is not stale. A fixed-width
    /// container (`_widthLimitInPixels != -1`) wraps at once even before the
    /// first draw: `Refresh` falls back to `Main.ChatLineWidthLimit` only
    /// when `_widthLimitInPixels == -1` (`:65-69`). `None` before the first
    /// draw (the monitor has no screen width yet).
    last_width_limit: Option<i32>,
    /// `RemadeChatMonitor._lastChatWidthLimit` (`RemadeChatMonitor.cs:21`) as
    /// last latched by [`Self::refresh_width_limit`]: only a change of this
    /// update-side `Main.ChatLineWidthLimit` invalidates `-1` containers
    /// (`:116-130`), independent of the draw-reported [`Self::last_width_limit`]
    /// (whose map-tail path may still compute a different value, A08-0151).
    last_refresh_limit: Option<i32>,
    /// `Main.cs:18322-18330` — the chat scroll polls the **key state** once
    /// per game update: Up wins over Down (`else if`), and `Offset(0)` runs
    /// on every tick. The event loop writes the held flags; [`Self::update`]
    /// performs the poll (K8-13b).
    pub scroll_up_held: bool,
    pub scroll_down_held: bool,
    /// `Main.GetInputText`'s held-Backspace repeat machine (`Main.cs:
    /// 20089-20107`): the rate/count pair stepped once per update, plus the
    /// held/held-old pair the caller sets from the live key state. Wiring
    /// this into the chat input closes the clipboard/Ctrl half of K8-6 and
    /// the repeat half of K8-21.
    pub backspace_repeat: crate::ui::keyboard::BackspaceRepeat,
    pub backspace_held: bool,
    pub backspace_held_old: bool,
    /// Host relay capture (`Main.cs:18635-18646`): the lines appended during
    /// the current command pass (before the 500-line cap trim), in push order,
    /// as `(original, color, wire_text, broadcast)`. `None` outside a send;
    /// `execute_command_with_deaths` arms it and the frame loop drains it with
    /// [`Self::take_relay_out`] (c2035).
    relay_out: Option<Vec<(String, [u8; 3], Option<WireText>, bool)>>,
}

impl ChatMonitor {
    /// `Main.mouseTextColor` as the live byte (`ItemRarity.GetColor`,
    /// `ItemRarity.cs:29`: `new Color(mouseTextColor, mouseTextColor,
    /// mouseTextColor, mouseTextColor)`; `WaveColor` `ChatManager.cs:38-44`
    /// reads the same raw byte — no 0→255 substitution).
    fn mouse_text_color(&self) -> u8 {
        self.wave_color
    }

    /// `RemadeChatMonitor.AddNewMessage` (`:40-52`): insert at the head,
    /// trim past the 500-line cap. The container's `SetContents`
    /// (`ChatMessageContainer.cs:27-35`) arms the 600-tick visibility
    /// timer — the new line belongs to the always-visible corner set
    /// immediately.
    pub fn new_text(&mut self, text: impl Into<String>, color: [u8; 3]) {
        self.new_text_with_limit(text, color, -1);
    }

    /// [`Self::new_text`] over the live `Main.rand` stream
    /// (`NamedRngs::global`): the `[i/pN:…]` `Item.Prefix` reroll draws on it
    /// (`Item.cs:538-568`).
    pub(crate) fn new_text_rng(
        &mut self,
        text: impl Into<String>,
        color: [u8; 3],
        rng: &mut dyn crate::prefix::PrefixRandom,
    ) {
        let raw = text.into();
        self.push_text(raw.clone(), raw, color, -1, true, None, Some(rng));
    }

    /// `Main.NewTextMultiline` with the container's fixed `_widthLimitInPixels`
    /// (`ChatMessageContainer.cs:13-43`): `-1` follows the live
    /// `ChatLineWidthLimit`, a non-negative value wraps at that width forever
    /// (`Wiring.cs:1204/1215` sign text, `MessageBuffer.cs:3755` net text).
    pub fn new_text_with_limit(
        &mut self,
        text: impl Into<String>,
        color: [u8; 3],
        width_limit: i32,
    ) {
        let raw = text.into();
        self.push_text(raw.clone(), raw, color, width_limit, true, None, None);
    }

    /// `ChatHelper.SendChatMessageToClient` (`ChatHelper.cs:15-44`): the
    /// targeted commands' output (`/help`, `/players`, `/p`'s no-team error)
    /// stays local - the host relay skips `ChatLine::broadcast == false`
    /// lines (F10).
    pub fn new_text_local(&mut self, text: impl Into<String>, color: [u8; 3]) {
        let raw = text.into();
        self.push_text(raw.clone(), raw, color, -1, false, None, None);
    }

    /// [`Self::new_text`] carrying the command's `NetworkText`
    /// (`NetworkText.cs:44-63`): broadcast command outputs (`/roll`,
    /// `/death`, `/alldeath`, ...) keep their Formattable/Key mode on the
    /// wire (`NetTextModule.SerializeServerMessage`).
    pub fn new_text_net(&mut self, wire: WireText, color: [u8; 3]) {
        let text = wire.resolve();
        self.push_text(text.clone(), text, color, -1, true, Some(wire), None);
    }

    /// [`Self::new_text_local`] carrying its `NetworkText`
    /// (`/help`'s Formattable template): targeted, still `!broadcast`.
    pub fn new_text_local_net(&mut self, wire: WireText, color: [u8; 3]) {
        let text = wire.resolve();
        self.push_text(text.clone(), text, color, -1, false, Some(wire), None);
    }

    /// `ChatMonitor::new_text` with a distinct wire form: `text` is parsed and
    /// drawn (the Say line carries the name prefix), while `original` is what
    /// the host relays (`app/loop.rs`). The C# puts the **bare** text on the
    /// wire and each receiver prepends `[n:name]` (`ChatHelper.cs:81-98`, F3),
    /// so the Say path passes the bare text here.
    pub fn new_text_wire(
        &mut self,
        text: impl Into<String>,
        original: impl Into<String>,
        color: [u8; 3],
    ) {
        self.push_text(text, original, color, -1, true, None, None);
    }

    /// [`Self::new_text_wire`] over the live `Main.rand` stream: the parsed
    /// form's `[i/pN:…]` `Item.Prefix` reroll draws on `rng` (the wire form is
    /// untouched).
    pub(crate) fn new_text_wire_rng(
        &mut self,
        text: impl Into<String>,
        original: impl Into<String>,
        color: [u8; 3],
        rng: &mut dyn crate::prefix::PrefixRandom,
    ) {
        self.push_text(text, original, color, -1, true, None, Some(rng));
    }

    fn push_text(
        &mut self,
        text: impl Into<String>,
        original: impl Into<String>,
        color: [u8; 3],
        width_limit: i32,
        broadcast: bool,
        wire_text: Option<WireText>,
        rng: Option<&mut dyn crate::prefix::PrefixRandom>,
    ) {
        // `ChatMessageContainer.SetContents` stores the original text + base
        // colour; the `ChatManager.ParseMessage` walk happens in `Refresh`
        // (`:62-77`). The port parses at append (the colour pair is fixed),
        // keeps the wire line for the host relay and the flat visible text for
        // the headless tests/draw fallback; a live-width (`-1`) line is
        // re-parsed from the same display text on a width-limit change
        // (`refresh_width_limit`, A08-0234).
        let raw = text.into();
        let original = original.into();
        let spans = match rng {
            Some(r) => parse_message_with_rng(&raw, color, self.mouse_text_color(), r),
            None => parse_message_with(&raw, color, self.mouse_text_color()),
        };
        let text: String = spans.iter().map(|s| s.text.as_str()).collect();
        // `ChatMessageContainer.SetContents` arms `_timeLeft` then calls
        // `Refresh` (`:33-34`), so the `LineCount` the offset clamp walks is
        // already the wrapped count. `Refresh` wraps at `_widthLimitInPixels`
        // when it is not `-1`, else at the live `Main.ChatLineWidthLimit`
        // (`:65-69`) — a fixed-width line therefore wraps immediately even
        // before any draw; a `-1` line uses the last live limit the draw
        // reported. Wrap now with the bitmap fallback metric, and let the
        // next draw re-wrap with the real `MouseText` font.
        let live_limit = if width_limit == -1 {
            self.last_width_limit
        } else {
            Some(width_limit)
        };
        let (lines, span_lines, wrap_width) = match live_limit {
            Some(limit) => {
                let span_lines = layout_snippets(
                    None,
                    &spans,
                    limit as f32,
                    MAX_CHAT_LINES,
                    crate::lang::active_culture(),
                );
                let lines: Vec<String> = span_lines
                    .iter()
                    .map(|row| row.iter().map(|s| s.text.as_str()).collect())
                    .collect();
                (lines, span_lines, limit)
            }
            None => (Vec::new(), Vec::new(), i32::MIN),
        };
        let relay = self
            .relay_out
            .as_ref()
            .map(|_| (original.clone(), color, wire_text.clone(), broadcast));
        let mut line = ChatLine {
            parse_text: raw,
            original,
            text,
            color,
            time_left: MESSAGE_SHOW_TIME,
            spans,
            broadcast,
            wire_text,
            lines,
            span_lines,
            rows: Vec::new(),
            wrap_width,
            prepared_with_font: false,
            width_limit,
        };
        line.rebuild_rows();
        self.messages.insert(0, line);
        while self.messages.len() > MESSAGE_CAP {
            self.messages.pop();
        }
        if let (Some(queue), Some(line)) = (self.relay_out.as_mut(), relay) {
            queue.push(line);
        }
        // `Main.NewText`'s `SoundEngine.PlaySound(12)` tail (`Main.cs:64635`;
        // the multiline twin `:64641` folds into the same append) — W4-g23
        // wires the centralized cue here; the App drains it per frame.
        self.pending_cues
            .push(crate::main_sounds_batch3::new_text_cue());
    }

    /// W4-g23 — drains the `NewText` cue queue: the legacy ids the appends
    /// recorded since the last drain, in append order. The frame loop plays
    /// each (`12` → `Menu_Tick`); one cue per line, like the C# tail.
    pub fn take_pending_cues(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.pending_cues)
    }

    /// c2035 — drains the lines appended by the last command pass
    /// (`Main.cs:18635-18646`): the host relay broadcasts exactly these
    /// (`broadcast == true`), independent of the 500-line monitor cache. The
    /// order is push order (the C# command's call order).
    pub fn take_relay_out(&mut self) -> Vec<(String, [u8; 3], Option<WireText>, bool)> {
        self.relay_out.take().unwrap_or_default()
    }

    /// W4-g23 — the App-side drain of [`Self::take_pending_cues`]: plays each
    /// queued `NewText` tail through `Audio` (12 → `Menu_Tick`, the
    /// `Main.cs:64635`/`:64641` ids). The frame loop calls this once per
    /// frame; the achievement subscriber calls it inline after its append.
    pub fn drain_new_text_cues(&mut self, audio: &mut crate::audio::Audio) {
        for id in self.take_pending_cues() {
            // AUDIT-4 c3891: the chat-line cue is legacy 10/11/12
            // (`Main.cs:64635`/`:64641`), the single-voice menu pool (cases
            // 10/11/12 Stop+re-create, case 12 focus-gated) — route it there.
            audio.play_menu(match id {
                10 => "Menu_Open",
                11 => "Menu_Close",
                _ => "Menu_Tick", // 12
            });
        }
    }

    /// `RemadeChatMonitor.Update`'s width check (`RemadeChatMonitor.cs:116-130`)
    /// + the `Refresh` re-parse half of `ChatMessageContainer.Update`
    /// (`ChatMessageContainer.cs:37-43,60-77`): when `Main.ChatLineWidthLimit`
    /// changes, every live-width (`-1`) container is invalidated
    /// (`OnWidthLimitChanged`) and its next update re-runs
    /// `Utils.WordwrapStringSmart(OriginalText, _color, ...)` → `ChatManager.
    /// ParseMessage` (`Utils.cs:854-871`). That parse draws the `[i/pN:…]`
    /// `Item.Prefix` reroll on the live `Main.rand` and re-reads the live
    /// `Main.mouseTextColor` (rarity-0 fallback), so the cached append-time
    /// spans must be replaced, not just re-laid out (A08-0234). Fixed-width
    /// containers never invalidate (`:39-42`). The first call only latches the
    /// limit (the C# `_lastChatWidthLimit` is already latched long before
    /// in-world messages exist; append-time parses are the `SetContents`
    /// `Refresh`).
    pub(crate) fn refresh_width_limit(
        &mut self,
        width_limit: i32,
        mouse_text_color: u8,
        font: Option<&crate::assets::UiFont>,
        rng: &mut dyn crate::prefix::PrefixRandom,
    ) {
        let changed = matches!(self.last_refresh_limit, Some(prev) if prev != width_limit);
        self.last_refresh_limit = Some(width_limit);
        self.last_width_limit = Some(width_limit);
        if !changed {
            return;
        }
        let culture = crate::lang::active_culture();
        for line in &mut self.messages {
            if line.width_limit != -1 {
                continue;
            }
            let spans = parse_message_with_rng(
                &line.parse_text,
                line.color,
                mouse_text_color,
                rng,
            );
            line.text = spans.iter().map(|s| s.text.as_str()).collect();
            line.spans = spans;
            line.span_lines = layout_snippets(
                font,
                &line.spans,
                width_limit as f32,
                MAX_CHAT_LINES,
                culture,
            );
            line.lines = line
                .span_lines
                .iter()
                .map(|row| row.iter().map(|s| s.text.as_str()).collect())
                .collect();
            line.wrap_width = width_limit;
            line.prepared_with_font = font.is_some();
            line.rebuild_rows();
        }
    }

    /// `ChatMessageContainer.Refresh` (`ChatMessageContainer.cs:60-77`) over
    /// the whole log: wraps every container whose `_widthLimitInPixels`
    /// differs from the live `Main.ChatLineWidthLimit` into at most
    /// [`MAX_CHAT_LINES`] rows via `Utils.WordwrapStringSmart(..., limit, 10)`
    /// (`:70`), whose body is `ChatManager.LayoutSnippets`
    /// (`Utils.cs:840-858`). `RemadeChatMonitor.Update` invalidates on a
    /// limit change (`:117-124`); the per-container `wrap_width` comparison
    /// folds that in, and the `Refresh` re-parse lives in
    /// [`Self::refresh_width_limit`] (A08-0234). `font = None` is the bitmap
    /// fallback (`text_wrap`'s 8 px/char stand-in).
    pub fn prepare_wrap(
        &mut self,
        font: Option<&crate::assets::UiFont>,
        width_limit: i32,
    ) {
        let culture = crate::lang::active_culture();
        self.last_width_limit = Some(width_limit);
        for line in &mut self.messages {
            // `OnWidthLimitChanged` invalidates only the `-1` containers
            // (`ChatMessageContainer.cs:39-43`); a fixed-width line keeps its
            // own limit across resizes (F7). Any other negative value is a
            // fixed limit passed straight to `WordwrapStringSmart` (`:65-69`),
            // whose `maxWidth >= 0f`/`<= 0` gates leave it unwrapped (A08-0060).
            let limit = if line.width_limit == -1 {
                width_limit
            } else {
                line.width_limit
            };
            // A line appended between two draws was pre-wrapped with the
            // bitmap metric ([`Self::push_text`]); re-wrap it once with the
            // real font. After that the width comparison alone invalidates.
            if line.wrap_width != limit || (font.is_some() && !line.prepared_with_font) {
                line.span_lines =
                    layout_snippets(font, &line.spans, limit as f32, MAX_CHAT_LINES, culture);
                line.lines = line
                    .span_lines
                    .iter()
                    .map(|row| row.iter().map(|s| s.text.as_str()).collect())
                    .collect();
                line.wrap_width = limit;
                line.prepared_with_font = font.is_some();
                line.rebuild_rows();
            }
        }
    }

    /// `Main.DoUpdate_HandleChat`'s input-width trim (`Main.cs:18338-18345`):
    /// after any text change, while `GetStringSize(chatText).X > ChatLineWidthLimit -
    /// 10`, `Main.chatText = Utils.TrimUserString(chatText, chatText.Length - 1 -
    /// max(0, (int)(x - limit) / 100))`. Characters disappear from the tail one
    /// (or more) per pass, so the input can never run off-screen (K8-6). The
    /// caller supplies the `GetStringSize` measure (the Mouse_Text sheet).
    pub fn trim_input_width(&mut self, width_limit: i32, measure: impl Fn(&str) -> f32) {
        // `Main.cs:18338-18346` runs only inside `if (text != Main.chatText)`
        // — a resize with no input change never trims (F13).
        if !self.text_dirty {
            return;
        }
        self.text_dirty = false;
        let max = (width_limit - 10) as f32;
        // `ChatManager.GetStringSize` measures the PARSED snippets
        // (`:18341`), not the raw markup; the glyph's `UniqueDraw` is
        // 26*scale and the item's is 32*0.75 = 24 px (`ChatManager.cs:
        // 138-148`, `ItemTagHandler.cs:41-49`).
        loop {
            let x = measured_snippet_width(&self.text, &measure);
            if x <= max {
                break;
            }
            // `(int)(x - num) / 100` (integer division after the truncating
            // cast), floored at 0.
            let remove = (((x - max) as i32) / 100).max(0) as usize;
            let units = self.text.encode_utf16().count();
            let keep = units.saturating_sub(1 + remove);
            if keep >= units {
                break; // no progress (empty/measure constant) — never spin
            }
            self.text = crate::ui::search_bar::trim_user_string(&self.text, keep);
            if self.text.is_empty() {
                break;
            }
        }
        // The single sound 12 for this change is played by the change path
        // (`Main.cs:18347-18350` fires once per `text != Main.chatText`
        // update); the trim must not queue a second one.
    }

    /// `ChatManager.AddChatText` (`ChatManager.cs:118-128`): append `tag`
    /// only while `GetStringSize(chatText + tag).X <= screenWidth - 330`
    /// (the port's `ChatLineWidthLimit - 10`); returns whether it appended.
    /// The caller opens the chat and plays 12 on `true` (ItemSlot.cs:735-743,
    /// Main.cs:39814-39821).
    pub fn add_chat_text(
        &mut self,
        tag: &str,
        width_limit: i32,
        measure: impl Fn(&str) -> f32,
    ) -> bool {
        let max = (width_limit - 10) as f32;
        let mut candidate = self.text.clone();
        candidate.push_str(tag);
        // `GetStringSize` parses the markup and measures each snippet's box
        // (an `[i:…]` is a 24 px icon, not its name text; `:120-122`).
        if measured_snippet_width(&candidate, &measure) > max {
            return false;
        }
        self.text = candidate;
        self.text_dirty = true;
        true
    }

    /// `DoUpdate_HandleChat`'s input half (`Main.cs:18314-18350`): runs once
    /// per update BEFORE the `CanPauseGame` return (`:17159` vs `:17194`), so
    /// the scroll poll and the Backspace repeat machine keep running while an
    /// auto-pause holds the world (F8). Closed, it is the C#
    /// `ChatMonitor.ResetOffset()` (`:18314-18318`) every frame.
    pub fn input_tick(&mut self) {
        if !self.open {
            // `Main.cs:18314-18318`: every update with `!drawingPlayerChat`
            // runs `Main.chatMonitor.ResetOffset()` (the corner log's window
            // starts at the newest line again).
            self.reset_offset();
            return;
        }
        // A09-0047 / `Main.cs:18599-18611`: with an active IME composition
        // (`imeCompositionActive`, mirrored by the non-empty preedit string)
        // the up/down scroll poll is skipped entirely — the keys belong to
        // the IME.
        let ime = !self.ime_composition.is_empty();
        if !ime {
            // `Main.cs:18321-18330`: the scroll polls the key state once per
            // update — Up's `if` wins over Down's `else if`. The event loop
            // mirrors the held keys into the two flags (K8-13b).
            if self.scroll_up_held {
                self.offset(1);
            } else if self.scroll_down_held {
                self.offset(-1);
            } else {
                // `Main.cs:18321-18330` always calls `Offset(linesOffset)`, even
                // at 0; `ClampMessageIndex` re-clamps the window (F17).
                self.offset(0);
            }
        }
        // `Main.cs:20089-20107`: the held-Backspace repeat machine. The
        // press edge is consumed by `backspace_press` (the event loop),
        // which leaves `backspace_held_old` false so the same-frame tick
        // takes the press-frame `else` arm; the held&old countdown starts on
        // the next update. The `!imeCompositionActive` gate (`:20369`) is the
        // same reset arm while a composition is live (A09-0047).
        if self
            .backspace_repeat
            .step_ime(self.backspace_held, self.backspace_held_old, ime)
        {
            if !self.text.is_empty() {
                delete_last_token(&mut self.text);
                // A Backspace change re-runs the width trim (`Main.cs:
                // 18336-18345` gates on `text != Main.chatText`) and plays
                // one sound 12.
                self.text_dirty = true;
                self.pending_cues.push(12);
            }
        }
        self.backspace_held_old = self.backspace_held;
    }

    /// `chatMonitor.Update()` (`Main.cs:17282`) → each container's
    /// `ChatMessageContainer.Update` (`ChatMessageContainer.cs:45-52`):
    /// one tick off every live `_timeLeft`, once per game update **outside**
    /// the `DoUpdateInWorld` gate. It sits after `CanPauseGame` (`:17194-
    /// 17199`), so the in-game pause freezes the timer (the `!paused` call).
    pub fn decay(&mut self) {
        for line in &mut self.messages {
            if line.time_left > 0 {
                line.time_left -= 1;
            }
        }
    }

    /// The pre-split convenience used by the unit witnesses: one input tick
    /// plus the timer decay. The frame loop calls [`Self::input_tick`] from
    /// the input section and [`Self::decay`] under its own pause gate.
    pub fn update(&mut self) {
        self.input_tick();
        self.decay();
    }

    /// The press edge of `Main.GetInputText`'s Backspace arm
    /// (`Main.cs:20108`): the edge trims once and the press frame takes the
    /// `else` branch of the repeat machine (rate 7 / count 15, no decrement,
    /// `:20383-20387`). `backspace_held_old` stays `false` so the same
    /// frame's `input_tick` also takes that press-frame `else` arm (setting
    /// `old = held`); the first held&&old decrement is the next update.
    pub fn backspace_press(&mut self) -> bool {
        self.backspace_repeat.step(true, false);
        let changed = !self.text.is_empty();
        if changed {
            delete_last_token(&mut self.text);
            // A Backspace change re-runs the width trim (F12) — the C# trims
            // on `text != Main.chatText` (`Main.cs:18336-18345`).
            self.text_dirty = true;
        }
        self.backspace_held = true;
        self.backspace_held_old = false;
        changed
    }

    /// `RemadeChatMonitor.Offset` (`RemadeChatMonitor.cs:131-135`) +
    /// `ClampMessageIndex` (`:137-168`): move the scrollback offset and clamp
    /// it to the log against the 10-**line** window. Clamping the line offset
    /// to `total_lines - SHOW_COUNT` is the walk's net result (it keeps the
    /// oldest displayed line inside the log).
    pub fn offset(&mut self, lines_offset: i32) {
        if lines_offset > 0 {
            self.start_line = self.start_line.saturating_add(lines_offset as usize);
        } else {
            // `_startChatLine += linesOffset` (`RemadeChatMonitor.cs:133`)
            // wraps unchecked; `unsigned_abs` avoids the debug panic on
            // negating `i32::MIN` (whose wrapped net result is 0 anyway).
            self.start_line = self
                .start_line
                .saturating_sub(lines_offset.unsigned_abs() as usize);
        }
        self.start_line = self
            .start_line
            .min(self.total_lines().saturating_sub(SHOW_COUNT));
    }

    /// `RemadeChatMonitor._messages`' line sum — the `LineCount` the offset
    /// and the draw window walk (`:57-70`, `:137-168`).
    pub fn total_lines(&self) -> usize {
        self.messages.iter().map(ChatLine::line_count).sum()
    }

    /// `RemadeChatMonitor.ResetOffset` (`:170-173`): closing the input snaps
    /// the log back to the newest line.
    pub fn reset_offset(&mut self) {
        self.start_line = 0;
    }

    /// `RemadeChatMonitor.DrawChat`'s visible window (`:55-97`): walk
    /// `_startChatLine` **lines** into the newest-first containers, then
    /// yield up to [`SHOW_COUNT`] rows; closed, the walk **breaks** at the
    /// first container whose 600-tick timer expired
    /// (`!(drawingPlayerChat | CanBeShownWhenChatIsClosed)`, `:79-82`) —
    /// an old container hides the newer-window tail behind it, exactly like
    /// the source. A wrapped container contributes each of its `LineCount`
    /// rows (`:90-96`) in **inversed** order (`GetSnippetWithInversedIndex`,
    /// `ChatMessageContainer.cs:54-58`): row 0 is the container's last wrapped
    /// line — the bottom screen row (`chat_row_anchor` puts row 0 lowest).
    pub fn visible_lines(&self, drawing_player_chat: bool) -> VisibleLines<'_> {
        let mut container = 0usize;
        let mut skip = self.start_line;
        let mut row_in_container = 0usize;
        // `while (num > 0 …)` (`:60-70`): skip whole containers to the
        // scrollback offset, then rows inside the landing container.
        while skip > 0 && container < self.messages.len() {
            let count = self.messages[container].line_count();
            if skip >= count {
                skip -= count;
                container += 1;
                row_in_container = 0;
            } else {
                row_in_container = skip;
                skip = 0;
            }
        }
        VisibleLines {
            messages: &self.messages,
            drawing_player_chat,
            container,
            row_in_container,
            shown: 0,
        }
    }

    /// `DoUpdate_HandleChat`'s send arm (`Main.cs:18355-18364`): the
    /// single-player `CreateOutgoingMessage` + `ProcessIncomingMessage`
    /// fold. A leading `/` routes the command table; an unknown command
    /// falls back to Say (`ChatCommandProcessor.cs:100-110`'s
    /// `_defaultCommand` arm).
    pub fn send(
        &mut self,
        raw: &str,
        player_name: &str,
        rng: &mut tr_core::UnifiedRandom,
        emotes: &mut crate::emotes::EmoteSystem,
    ) {
        self.send_with(raw, player_name, rng, emotes, None);
    }

    /// [`ChatMonitor::send`] with the chat-side player state the
    /// `DeathCommand` family reads (the death counters and the dead flag
    /// the outgoing gates check). The Say arm also queues the author's
    /// overhead intent ([`ChatMonitor::pending_overhead`]).
    pub fn send_with(
        &mut self,
        raw: &str,
        player_name: &str,
        rng: &mut tr_core::UnifiedRandom,
        emotes: &mut crate::emotes::EmoteSystem,
        player: Option<&crate::player::Player>,
    ) {
        // One send = one message: a stale intent never survives the pass.
        self.pending_overhead = None;
        self.pending_npc_emote_react = None;
        // `DoUpdate_HandleChat` (`Main.cs:18355`): the command processor runs
        // only for a non-empty `Main.chatText`; an empty Enter just closes.
        if raw.is_empty() {
            return;
        }
        // `ChatCommandProcessor.CreateOutgoingMessage` (`:82-97`): the prefix
        // is parsed on the SENDING side and the real command name travels on
        // the wire (F2). The local path then runs the same dispatch.
        let (command, text) = outgoing_command(raw);
        self.execute_command(&command, &text, player_name, rng, emotes, player);
    }

    /// `ChatCommandProcessor.ProcessIncomingMessage` (`:99-111`): dispatch by
    /// the command name; an unknown/empty name falls back to the default
    /// `Say` over the received text (`_defaultCommand`). The death counters
    /// come from the local `Player`; a host-dispatched peer passes its
    /// `net::PlayerNet` counters to [`Self::execute_command_with_deaths`].
    pub fn execute_command(
        &mut self,
        command: &str,
        text: &str,
        player_name: &str,
        rng: &mut tr_core::UnifiedRandom,
        emotes: &mut crate::emotes::EmoteSystem,
        player: Option<&crate::player::Player>,
    ) {
        self.execute_command_with_deaths(command, text, player_name, rng, emotes, player, None);
    }

    /// [`Self::execute_command`] with the sender's death counters
    /// `(numberOfDeathsPVE, numberOfDeathsPVP)` (`DeathCommand.cs:11`,
    /// `PVPDeathCommand.cs:11`, `AllDeathCommand.cs:12-26`) as
    /// `(deaths_pve, deaths_pvp)`. A relayed host command runs for a peer
    /// whose `net::PlayerNet` snapshot is not a `Player`, so the counters
    /// travel separately; `None` reads them from `player`.
    #[allow(clippy::too_many_arguments)]
    // The host relay's peer dispatch (`app/netmodules.rs`) is the caller.
    #[allow(dead_code)]
    pub fn execute_command_with_deaths(
        &mut self,
        command: &str,
        text: &str,
        player_name: &str,
        rng: &mut tr_core::UnifiedRandom,
        emotes: &mut crate::emotes::EmoteSystem,
        player: Option<&crate::player::Player>,
        deaths: Option<(i16, i16)>,
    ) {
        // One command = one bubble intent: a stale reaction never survives
        // the pass (also covers direct callers, e.g. the host relay's
        // scratch monitor).
        self.pending_npc_emote_react = None;
        // c2035 — arm the host-relay capture: every line this pass appends is
        // relayed verbatim like the C# outgoing-message broadcast
        // (`Main.cs:18635-18646`), independent of the 500-line monitor cache.
        self.relay_out = Some(Vec::new());
        // `Player.ChatColor()` (`Player.cs:35074-35082`) — the Say line and
        // the overhead both ride the player's difficulty colour (K8-7).
        let say_color = chat_color(player.map_or(0, |p| p.difficulty));
        match command {
            "Party" => {
                // `PartyChatCommand.ProcessIncomingMessage` (`:11-33`):
                // `team = Main.player[clientId].team; color = teamColor[team]`;
                // no team or single-player -> the no-team error to the sender
                // only (`SendNoTeamError`, `LegacyMultiplayer.10`); otherwise
                // an empty remainder appends nothing and a non-empty one is
                // sent in `team_color(team)` to every teammate (the host's own
                // line rides the monitor; `app/loop.rs` fans the wire line out
                // to the peers on the same team with the host's slot as the
                // author, mirroring `SendChatMessageToClientAs(clientId, …)`).
                let team = player.map_or(0, |p| p.team);
                if team == 0 || self.net_mode == 0 {
                    // `SendNoTeamError` (`:41`): `Lang.mp[10].ToNetworkText()` =
                    // `NetworkText.FromKey("LegacyMultiplayer.10")`.
                    self.new_text_local_net(
                        WireText::key("LegacyMultiplayer.10", Vec::new()),
                        COLOR_SERVER_MESSAGE,
                    );
                } else if !text.is_empty() {
                    let color = team_color(team as u8);
                    // `DisplayMessage`'s author arm (`ChatHelper.cs:84-88`):
                    // `NameTagHandler.GenerateTag(name) + " " + text` — brackets
                    // in the name are escaped so they stay literal text, not
                    // live markup (A08-0062); bare text on the wire.
                    self.new_text_wire(
                        format!("{} {text}", name_tag(player_name)),
                        text.to_string(),
                        color,
                    );
                    // The sender's own overhead arms (`ChatHelper.cs:86-87`).
                    self.pending_overhead = Some((text.to_string(), color));
                }
            }
            "Roll" => {
                // `RollCommand.ProcessIncomingMessage` (`:14-18`):
                // `NetworkText.FromFormattable("*{0} {1} {2}", name,
                // Lang.mp[9].ToNetworkText(), num)` where `Lang.mp[9]` is
                // `FromKey("LegacyMultiplayer.9")` (`LocalizedText.ToNetworkText`)
                // — "rolls a" (`Legacy.json:839`), in the ServerMessage color.
                // `Main.rand.Next(1, 101)` (`RollCommand.cs:14`) — the bare
                // `Main.rand` stream the caller feeds (`global`).
                let num = rng.next_range(1, 101);
                self.new_text_net(
                    WireText::formattable(
                        "*{0} {1} {2}",
                        vec![
                            WireText::literal(player_name),
                            WireText::key("LegacyMultiplayer.9", Vec::new()),
                            WireText::literal(num.to_string()),
                        ],
                    ),
                    COLOR_SERVER_MESSAGE,
                );
            }
            "RPS" => {
                // `RockPaperScissorsCommand.ProcessOutgoingMessage` (`:10-30`):
                // dead players are silenced (`:12-16`), the pick is
                // `NextFromList(RPSRock, RPSPaper, RPSScissors)` (`:23`)
                // shown as the 360-tick emote bubble.
                if self.net_mode != 2 && player.is_some_and(|p| p.dead) {
                    return;
                }
                // `Main.rand.NextFromList<int>(37, 38, 36)` (`RockPaperScissorsCommand.cs:23`).
                let pick = rng.next_from_slice(&[37i32, 38, 36]);
                emotes.new_bubble(pick);
                // `EmoteBubble.CheckForNPCsToReactToEmoteBubble(num,
                // Main.LocalPlayer)` (`RockPaperScissorsCommand.cs:23`).
                self.pending_npc_emote_react = Some(pick);
            }
            "Emote" => {
                // `EmoteCommand.ProcessIncomingMessage` (`EmoteCommand.cs:12-19`):
                // only a non-empty remainder broadcasts; the empty `/me`
                // appends nothing (K8-10). The third-person line uses the
                // hardcoded (200,100,0) and `NetworkText.FromLiteral`.
                if !text.is_empty() {
                    self.new_text(format!("*{player_name} {text}"), [200, 100, 0]);
                }
            }
            "Emoji" => {
                // `EmojiCommand.ProcessOutgoingMessage` (`:44-72`): the int
                // parse first, then the name table; a dead player is
                // silenced (`:46-49`, unless the host `Main.netMode == 2`), a
                // bad argument just consumes.
                if self.net_mode != 2 && player.is_some_and(|p| p.dead) {
                    return;
                }
                if let Some(id) = resolve_emoji_argument(text) {
                    emotes.new_bubble(id);
                    // `EmoteBubble.CheckForNPCsToReactToEmoteBubble(result,
                    // Main.LocalPlayer)` (`EmojiCommand.cs:81`).
                    self.pending_npc_emote_react = Some(id);
                }
            }
            "Help" => {
                // `HelpCommand.ComposeMessage` (`:39-64`): template `"{0}\n…\n"`
                // + one `FromKey("ChatCommandDescription.<name>")` substitution
                // per row, in `Language.FindAll` insertion order — the
                // `Content.en-US.Game.json:221-233` order (K8-12) — sent as one
                // Formattable `NetworkText` to the caller only. The monitor's
                // 10-row cap clips the tail, exactly like
                // `Utils.WordwrapStringSmart(..., 10)`.
                let keys = [
                    "ChatCommandDescription.Party",
                    "ChatCommandDescription.Emote",
                    "ChatCommandDescription.Playing",
                    "ChatCommandDescription.Roll",
                    "ChatCommandDescription.Emoji",
                    "ChatCommandDescription.RPS",
                    "ChatCommandDescription.Death",
                    "ChatCommandDescription.PVPDeath",
                    "ChatCommandDescription.AllDeath",
                    "ChatCommandDescription.BossDamage",
                    "ChatCommandDescription.AllPVPDeath",
                    "ChatCommandDescription.Help",
                ];
                let template: String = (0..keys.len()).map(|i| format!("{{{i}}}\n")).collect();
                let subs = keys
                    .iter()
                    .map(|k| WireText::key(k, Vec::new()))
                    .collect::<Vec<_>>();
                self.new_text_local_net(
                    WireText::formattable(&template, subs),
                    COLOR_SERVER_MESSAGE,
                );
            }
            "Playing" => {
                // `ListPlayersCommand.ProcessIncomingMessage` (`:12-16`):
                // `string.Join(", ", Main.player where player.active select
                // player.name)` in `ChatColors.ServerMessage`, targeted at
                // the caller (`SendChatMessageToClient`). The single-player
                // send has the one local player; the host relay supplies the
                // live roster through [`Self::command_roster`].
                let roster = if self.command_roster.is_empty() {
                    player_name.to_string()
                } else {
                    self.command_roster
                        .iter()
                        .map(|(name, _, _)| name.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                };
                self.new_text_local(roster, COLOR_SERVER_MESSAGE);
            }
            "Death" => {
                // `DeathCommand` (`:11-18`): `NetworkText.FromKey(key, name,
                // numberOfDeathsPVE)` — singular 25 at exactly 1, else 23 — in
                // the Death color. The host relayed a peer's `net::PlayerNet`
                // counters through `deaths`.
                let count = deaths.map_or_else(
                    || player.map_or(0, |p| p.deaths_pve),
                    |d| d.0 as i32,
                );
                let key = if count == 1 {
                    "LegacyMultiplayer.25"
                } else {
                    "LegacyMultiplayer.23"
                };
                self.new_text_net(
                    WireText::key(
                        key,
                        vec![
                            WireText::literal(player_name),
                            WireText::literal(count.to_string()),
                        ],
                    ),
                    COLOR_DEATH,
                );
            }
            "PVPDeath" => {
                // `PVPDeathCommand` (`:11-18`): the PVP counter, same keys.
                let count = deaths.map_or_else(
                    || player.map_or(0, |p| p.deaths_pvp),
                    |d| d.1 as i32,
                );
                let key = if count == 1 {
                    "LegacyMultiplayer.26"
                } else {
                    "LegacyMultiplayer.24"
                };
                self.new_text_net(
                    WireText::key(
                        key,
                        vec![
                            WireText::literal(player_name),
                            WireText::literal(count.to_string()),
                        ],
                    ),
                    COLOR_DEATH,
                );
            }
            "AllDeath" | "AllPVPDeath" => {
                // `AllDeathCommand`/`AllPVPDeathCommand` (`:12-25`): every
                // active player ordered by the death counter descending, one
                // `BroadcastChatMessage` line per player. The single-player
                // send has the one local player (falling back to the sender's
                // counters); the host relay supplies the live roster through
                // [`Self::command_roster`].
                let pvp = command == "AllPVPDeath";
                let fallback = match deaths {
                    Some((pve, pvp_count)) => (if pvp { pvp_count } else { pve }) as i32,
                    None => player.map_or(0, |p| {
                        if pvp { p.deaths_pvp } else { p.deaths_pve }
                    }),
                };
                let mut rows: Vec<(String, i32)> = if self.command_roster.is_empty() {
                    vec![(player_name.to_string(), fallback)]
                } else {
                    self.command_roster
                        .iter()
                        .map(|(name, pve, pvp_count)| {
                            (
                                name.clone(),
                                (if pvp { *pvp_count } else { *pve }) as i32,
                            )
                        })
                        .collect()
                };
                // `orderby x.numberOfDeaths… descending` (LINQ
                // `OrderByDescending`): stable, so ties keep the
                // `Main.player` slot order.
                rows.sort_by(|a, b| b.1.cmp(&a.1));
                for (name, count) in rows {
                    let key = if count == 1 {
                        if pvp {
                            "LegacyMultiplayer.26"
                        } else {
                            "LegacyMultiplayer.25"
                        }
                    } else if pvp {
                        "LegacyMultiplayer.24"
                    } else {
                        "LegacyMultiplayer.23"
                    };
                    self.new_text_net(
                        WireText::key(
                            key,
                            vec![
                                WireText::literal(name),
                                WireText::literal(count.to_string()),
                            ],
                        ),
                        COLOR_DEATH,
                    );
                }
            }
            "BossDamage" => {
                // `BossDamageCommand.ProcessIncomingMessage` (`:11-25`)
                // iterates `NPCDamageTracker.RecentAttempts()` and sends
                // `item.GetReport(Main.player[i])` in `ChatColors.World` to
                // every active player; with no tracked attempt it prints
                // **nothing** (never the help description). The App mirrors
                // the finished attempts' reports into `boss_damage_reports`
                // before the local dispatch (`app/loop.rs`).
                let reports = self.boss_damage_reports.clone();
                for report in reports {
                    self.new_text_net(WireText::literal(report), COLOR_WORLD);
                }
            }
            _ => {
                // The unknown-command fallback: Say consumes the text
                // (`ChatCommandProcessor.cs:100-110`). For a local prefix miss
                // `text` is the whole raw line, so `/say hi` shows
                // `<n> /say hi`; a host dispatch of an unknown id gets the
                // received remainder.
                self.say(text, player_name, say_color, rng);
            }
        }
    }
    /// `SayChatCommand.ProcessIncomingMessage` (`SayChatCommand.cs:9-18`) +
    /// `ChatHelper.DisplayMessage` (`ChatHelper.cs:81-98`): the message shows
    /// as `<name> {text}` in `Player.ChatColor()` (the caller passes the
    /// difficulty colour; classic is White). `ChatHelper.cs:88` prefixes
    /// `NameTagHandler.GenerateTag(name)` (`[n:Belsin]`), which
    /// `NameTagHandler.Parse` renders as `<Belsin>` (`NameTagHandler.cs:9-12`).
    fn say(
        &mut self,
        text: &str,
        player_name: &str,
        color: [u8; 3],
        rng: &mut dyn crate::prefix::PrefixRandom,
    ) {
        // `ChatHelper.cs:88` prefixes `NameTagHandler.GenerateTag(name)`
        // (`NameTagHandler.cs:13-16` escapes `[`/`]`), so markup in a name is
        // data, not a live tag (F9).
        let escaped = player_name.replace('[', "\\[").replace(']', "\\]");
        // The displayed line carries the name prefix; the wire/original form
        // stays bare so the receiver prepends it exactly once (F3).
        self.new_text_wire_rng(
            format!("[n:{escaped}] {text}"),
            text.to_string(),
            color,
            rng,
        );
        // `SayChatCommand.ProcessIncomingMessage` broadcasts AS the client
        // (`ChatHelper.cs:86-87`): the author's overhead arms with the
        // BARE text in the same `Player.ChatColor()`.
        self.pending_overhead = Some((text.to_string(), color));
    }
}

/// `Player.KillMe`'s death broadcast (`Player.cs:39301`): the literal
/// `(225, 25, 25)`, not `ChatColors.Death` (K8-8).
pub fn broadcast_death(chat: &mut ChatMonitor, text: &str) {
    // The C# line is the resolved NetworkText — "X was slain..." with the
    // name already inside (the DeathText rows carry `{0}`), so the port
    // broadcasts the final text as-is.
    chat.new_text(text.to_string(), COLOR_DEATH_BROADCAST);
}

/// The colored system line (`ChatHelper.DisplayMessage`'s flat form) — the
/// banner tallies and the other server announcements.
pub fn broadcast_death_text(chat: &mut ChatMonitor, text: &str, color: [u8; 3]) {
    chat.new_text(text, color);
}

/// `ChatHelper.BroadcastChatMessage(NetworkText, Color)` (`ChatHelper.cs:46-65`)
/// for a resolved system line when the caller has the host server at hand:
/// the local `ChatMonitor` row plus, when hosting (`netMode == 2`), the
/// `NetModule{TEXT}` fan-out to every client (`NetTextModule.
/// SerializeServerMessage` with author 255 — the `clock::announce_world`
/// shape). A `netMode == 1` client neither displays nor sends (`:53`): the
/// host's TEXT packet is its display path. `server = None` with
/// `is_client = false` is single-player (local row only). A05-0029.
pub fn broadcast_world_text(
    chat: &mut ChatMonitor,
    server: Option<&crate::net::Server>,
    is_client: bool,
    text: &str,
    color: [u8; 3],
) {
    if is_client {
        return;
    }
    chat.new_text(text, color);
    if let Some(server) = server {
        use crate::app::netmodules::ModuleBody;
        let sm = crate::app::netmodules::ServerMessage {
            author: 255,
            text: text.to_string(),
            color: crate::net::Rgb(color[0], color[1], color[2]),
        };
        server.broadcast(&crate::net::S2c::NetModule {
            module: crate::app::netmodules::module_id::TEXT,
            body: sm.encode(),
        });
    }
}

/// `ChatHelper.BroadcastChatMessage(NetworkText, Color)` (`ChatHelper.cs:46-65`)
/// for a keyed `NetworkText` world announcement (A09-0202/0203/0204): the
/// local `ChatMonitor` row over `wire.resolve()` plus, when hosting
/// (`netMode == 2`), the keyed `NetModule{TEXT}` fan-out
/// (`NetTextModule.SerializeServerMessage` with author 255,
/// `NetTextModule.cs:24-31`) so each client resolves the key in its own
/// culture. A `netMode == 1` client neither displays nor sends (`:53`).
pub fn broadcast_world_wire(
    chat: &mut ChatMonitor,
    server: Option<&crate::net::Server>,
    is_client: bool,
    wire: &WireText,
    color: [u8; 3],
) {
    if is_client {
        return;
    }
    chat.new_text(wire.resolve(), color);
    if let Some(server) = server {
        server.broadcast(&crate::net::S2c::NetModule {
            module: crate::app::netmodules::module_id::TEXT,
            body: crate::app::netmodules::ServerMessage::net_text_body(
                255,
                wire,
                crate::net::Rgb(color[0], color[1], color[2]),
            ),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text_says_with_the_name_tag() {
        // `SayChatCommand` + `DisplayMessage`'s `{name-tag} {text}` prefix.
        let mut chat = ChatMonitor::default();
        chat.send("hello world", "Belsin", &mut tr_core::UnifiedRandom::new(1), &mut crate::emotes::EmoteSystem::default());
        assert_eq!(chat.messages[0].text, "<Belsin> hello world");
        assert_eq!(chat.messages[0].color, [255, 255, 255]);
        // F3: the wire/original form is BARE (the receiver prepends the tag).
        assert_eq!(chat.messages[0].original, "hello world");
        // The author arm (`ChatHelper.cs:86-87`): the overhead intent
        // carries the BARE text, not the name-tag line.
        assert_eq!(
            chat.pending_overhead,
            Some(("hello world".to_string(), [255, 255, 255]))
        );
    }

    /// F2: the client sends the real `ChatCommandAttribute` name, not `""`
    /// (`ChatMessage.cs:16-21`, `SayChatCommand.cs:6`,
    /// `PartyChatCommand.cs:6`).
    #[test]
    fn outgoing_command_sends_the_real_csharp_name() {
        assert_eq!(outgoing_command("hello"), ("Say".into(), "hello".into()));
        assert_eq!(
            outgoing_command("/p hi there"),
            ("Party".into(), "hi there".into())
        );
        assert_eq!(outgoing_command("/p"), ("Party".into(), "".into()));
        assert_eq!(outgoing_command("/me waves"), ("Emote".into(), "waves".into()));
        assert_eq!(outgoing_command("/roll"), ("Roll".into(), "".into()));
        // `Say` has no prefix, so `/say hi` falls through to the default with
        // the whole line (`ChatCommandProcessor.cs:92-96`).
        assert_eq!(outgoing_command("/say hi"), ("Say".into(), "/say hi".into()));
        // An unknown slash command also keeps the whole line.
        assert_eq!(outgoing_command("/nope x"), ("Say".into(), "/nope x".into()));
    }

    /// c0532 — `LocalizedText.ParseCommandPrefix` (`LocalizedText.cs:186-193`)
    /// + `ChatCommandProcessor.CreateOutgoingMessage` (`:82-97`): the active
    /// culture's `ChatCommand.*` prefixes AND their en-US `EnglishValue`s
    /// both route, case-insensitively (`Utils.ParseCommandPrefix`,
    /// `Utils.cs:2983-3000`), and the emoji aliases (`EmojiCommand.cs:33-40`)
    /// accept the localized and English `EmojiName` rows.
    #[test]
    fn localized_and_english_command_prefixes_route_in_a_russian_locale() {
        struct RestoreEnglish;
        impl Drop for RestoreEnglish {
            fn drop(&mut self) {
                crate::lang::init(tr_core::localization::GameCulture::English);
            }
        }
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::Russian);
        let _restore = RestoreEnglish;
        // `ru-RU.Game.json:205-220` + `ru-RU.Legacy.json:826,836,838`.
        assert_eq!(
            outgoing_command("/в привет"),
            ("Party".into(), "привет".into())
        );
        // Case-insensitive (`Utils.cs:2986` `StartsWith(..., ignoreCase: true)`).
        assert_eq!(
            outgoing_command("/В привет"),
            ("Party".into(), "привет".into())
        );
        assert_eq!(outgoing_command("/ПОМОЩЬ"), ("Help".into(), "".into()));
        assert_eq!(outgoing_command("/я машет"), ("Emote".into(), "машет".into()));
        assert_eq!(outgoing_command("/э heart"), ("Emoji".into(), "heart".into()));
        assert_eq!(outgoing_command("/помощь"), ("Help".into(), "".into()));
        assert_eq!(outgoing_command("/игроки"), ("Playing".into(), "".into()));
        // `ChatInitializer.cs:19-20` registers Party (`/в`) before
        // ListPlayersCommand: `ParseCommandPrefix("/в игре", "/в")` matches
        // Party with the remainder "игре" — the `/в игре` row is shadowed.
        assert_eq!(outgoing_command("/в игре"), ("Party".into(), "игре".into()));
        assert_eq!(outgoing_command("/жребий"), ("Roll".into(), "".into()));
        // The English `EnglishValue` half still routes in ru-RU.
        assert_eq!(outgoing_command("/p hi"), ("Party".into(), "hi".into()));
        assert_eq!(outgoing_command("/HELP"), ("Help".into(), "".into()));
        assert_eq!(outgoing_command("/heart"), ("Emoji".into(), "сердце".into()));
        // `Utils.ParseCommandPrefix` needs end-of-string or exactly one
        // space; extra spaces stay in the remainder.
        assert_eq!(outgoing_command("/p  two"), ("Party".into(), " two".into()));
        assert_eq!(outgoing_command("/px"), ("Say".into(), "/px".into()));
        // `/э heart`'s English emoji name resolves through `EqualsCommand`
        // (`LocalizedText.cs:176-184`), alongside the localized name.
        assert_eq!(resolve_emoji_argument("heart"), Some(0));
        assert_eq!(resolve_emoji_argument("сердце"), Some(0));
    }

    /// c0535 — `ChatManager.LayoutSnippets` (`ChatManager.cs:153-174`) +
    /// `Utils.WordwrapStringSmart` (`Utils.cs:854-868`): every '\n' advances
    /// the line (`pos.X = 0; line++`) and the next row materializes only when
    /// a snippet lands on it. A span ending in '\n' must leave the next span
    /// on the next row (not glued), and a trailing '\n' on the last span must
    /// not add an empty tail row.
    #[test]
    fn a_trailing_newline_in_a_span_starts_the_next_span_on_a_new_row() {
        let mut chat = ChatMonitor::default();
        chat.open = true;
        chat.new_text("abc\n[c/FF0000:def]", COLOR_DEATH);
        chat.prepare_wrap(None, 400);
        assert_eq!(chat.messages[0].line_count(), 2);
        let rows: Vec<_> = chat.visible_lines(true).collect();
        // `GetSnippetWithInversedIndex`: bottom-up, row 0 is the last line.
        assert_eq!(rows[0].text, "def");
        assert_eq!(rows[0].spans[0].color, [255, 0, 0]);
        assert_eq!(rows[1].text, "abc");
        assert_eq!(rows[1].spans[0].color, COLOR_DEATH);
        // The last span's trailing '\n' leaves no empty tail row.
        let mut lone = ChatMonitor::default();
        lone.new_text("abc\n", COLOR_DEATH);
        lone.prepare_wrap(None, 400);
        assert_eq!(lone.messages[0].line_count(), 1);
        assert_eq!(lone.visible_lines(true).next().unwrap().text, "abc");
    }

    /// F3: `NameTagHandler.GenerateTag` escapes the brackets the receiver's
    /// tag parser unescapes (`NameTagHandler.cs:7-16`).
    #[test]
    fn name_tag_escapes_brackets() {
        assert_eq!(name_tag("Belsin"), "[n:Belsin]");
        assert_eq!(name_tag("a[b]c"), "[n:a\\[b\\]c]");
        assert_eq!(team_color(0), [255, 255, 255]);
        assert_eq!(team_color(1), [218, 59, 59]);
    }

    /// A non-Say command never arms the overhead (`BroadcastChatMessage`
    /// uses author 255 — `ChatHelper.cs:46-49`, no `NewMessage`), and a
    /// stale intent from an earlier send does not survive the next pass.
    #[test]
    fn only_say_arms_the_overhead_intent() {
        let mut chat = ChatMonitor::default();
        chat.send("first line", "Belsin", &mut tr_core::UnifiedRandom::new(1), &mut crate::emotes::EmoteSystem::default());
        assert!(chat.pending_overhead.is_some());
        chat.send("/roll", "Belsin", &mut tr_core::UnifiedRandom::new(7), &mut crate::emotes::EmoteSystem::default());
        assert_eq!(chat.pending_overhead, None);
    }

    #[test]
    fn the_commands_route_and_the_unknown_falls_back_to_say() {
        let mut chat = ChatMonitor::default();
        chat.send("/roll", "Belsin", &mut tr_core::UnifiedRandom::new(7), &mut crate::emotes::EmoteSystem::default());
        assert!(
            chat.messages[0]
                .text
                .starts_with(&format!("*Belsin {} ", crate::lang::mp(9))),
            "`/roll` uses Lang.mp[9] (`RollCommand.cs:14`)"
        );
        let num: u32 = chat.messages[0].text.rsplit(' ').next().unwrap().parse().unwrap();
        assert!((1..=100).contains(&num));
        assert_eq!(chat.messages[0].color, COLOR_SERVER_MESSAGE);
        // The roster command lists the local player.
        chat.send("/players", "Belsin", &mut tr_core::UnifiedRandom::new(7), &mut crate::emotes::EmoteSystem::default());
        assert_eq!(chat.messages[0].text, "Belsin");
        // An unknown command says the raw text (the `_defaultCommand` arm).
        chat.send("/frobnicate now", "Belsin", &mut tr_core::UnifiedRandom::new(7), &mut crate::emotes::EmoteSystem::default());
        assert_eq!(chat.messages[0].text, "<Belsin> /frobnicate now");
        // `/say` has NO ChatCommand prefix (Say is the default command), so
        // it falls through to Say with the raw slash text (K8-9).
        chat.send("/say hi there", "Belsin", &mut tr_core::UnifiedRandom::new(7), &mut crate::emotes::EmoteSystem::default());
        assert_eq!(chat.messages[0].text, "<Belsin> /say hi there");
    }

    #[test]
    fn the_log_caps_at_500_newest_first() {
        let mut chat = ChatMonitor::default();
        for i in 0..600 {
            chat.new_text(format!("line {i}"), COLOR_DEATH);
        }
        assert_eq!(chat.messages.len(), 500);
        assert_eq!(chat.messages[0].text, "line 599");
        assert_eq!(chat.messages[499].text, "line 100");
    }

    #[test]
    fn the_death_commands_read_the_counters() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut chat = ChatMonitor::default();
        let mut p = crate::player::Player::spawn(&tr_core::World::new("t".into(), 64, 800));
        p.deaths_pve = 3;
        p.deaths_pvp = 1;
        let emotes = &mut crate::emotes::EmoteSystem::default();
        chat.send_with("/death", "Belsin", &mut tr_core::UnifiedRandom::new(7), emotes, Some(&p));
        // `LegacyMultiplayer.23` = "*{0} was slain {1} times."
        assert_eq!(chat.messages[0].text, "*Belsin was slain 3 times.");
        assert_eq!(chat.messages[0].color, COLOR_DEATH);
        // The PVP counter: `LegacyMultiplayer.24` = "*{0} was slain by other
        // players {1} times."
        chat.send_with("/pvpdeath", "Belsin", &mut tr_core::UnifiedRandom::new(7), emotes, Some(&p));
        assert_eq!(
            chat.messages[0].text,
            "*Belsin was slain by other players 1 time."
        );
        // One death switches to the singular key (`:25`/`:26`).
        p.deaths_pve = 1;
        p.deaths_pvp = 1;
        chat.send_with("/death", "Belsin", &mut tr_core::UnifiedRandom::new(7), emotes, Some(&p));
        assert_eq!(chat.messages[0].text, "*Belsin was slain 1 time.");
        chat.send_with("/pvpdeath", "Belsin", &mut tr_core::UnifiedRandom::new(7), emotes, Some(&p));
        assert_eq!(
            chat.messages[0].text,
            "*Belsin was slain by other players 1 time."
        );
    }

    /// A host-relayed peer has no `Player` (its snapshot is `net::PlayerNet`),
    /// so the sender's `numberOfDeathsPVE/PVP` pair reaches the command
    /// through `execute_command_with_deaths` (`DeathCommand.cs:11`,
    /// `PVPDeathCommand.cs:11`, `AllDeathCommand.cs:12-26`).
    #[test]
    fn relayed_death_commands_read_the_peer_counters() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut chat = ChatMonitor::default();
        let mut emotes = crate::emotes::EmoteSystem::default();
        let mut rng = tr_core::UnifiedRandom::new(7);
        chat.execute_command_with_deaths(
            "Death",
            "",
            "Peer",
            &mut rng,
            &mut emotes,
            None,
            Some((4, 2)),
        );
        assert_eq!(chat.messages[0].text, "*Peer was slain 4 times.");
        assert_eq!(chat.messages[0].color, COLOR_DEATH);
        chat.execute_command_with_deaths(
            "PVPDeath",
            "",
            "Peer",
            &mut rng,
            &mut emotes,
            None,
            Some((4, 1)),
        );
        assert_eq!(
            chat.messages[0].text,
            "*Peer was slain by other players 1 time."
        );
        // C# formats the raw signed int (`DeathCommand.cs:13`), no clamp:
        // a negative wire counter prints as-is (e.g. "-1 times").
        chat.execute_command_with_deaths(
            "AllDeath",
            "",
            "Peer",
            &mut rng,
            &mut emotes,
            None,
            Some((-1, 0)),
        );
        assert_eq!(chat.messages[0].text, "*Peer was slain -1 times.");
    }

    #[test]
    fn the_party_command_errors_without_a_team() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        // `PartyChatCommand.SendNoTeamError` (`LegacyMultiplayer.10`).
        let mut chat = ChatMonitor::default();
        chat.send_with(
            "/p hi",
            "Belsin",
            &mut tr_core::UnifiedRandom::new(7),
            &mut crate::emotes::EmoteSystem::default(),
            None,
        );
        assert_eq!(chat.messages[0].text, "You are not in a team!");
        assert_eq!(chat.messages[0].color, COLOR_SERVER_MESSAGE);
    }

    /// `PartyChatCommand.ProcessIncomingMessage` (`:11-33`): a team member
    /// (`team != 0`, multiplayer netMode != 0) fans the line out in
    /// `team_color(team)`; empty text appends nothing; single-player
    /// (netMode 0) and team 0 answer `LegacyMultiplayer.10` only.
    #[test]
    fn the_party_command_fans_out_for_a_team_in_multiplayer() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut p = crate::player::Player::spawn(&tr_core::World::new("t".into(), 64, 800));
        p.team = 2;
        let mut chat = ChatMonitor::default();
        chat.net_mode = 2;
        chat.send_with(
            "/p hi",
            "Belsin",
            &mut tr_core::UnifiedRandom::new(7),
            &mut crate::emotes::EmoteSystem::default(),
            Some(&p),
        );
        assert_eq!(chat.messages[0].text, "<Belsin> hi");
        assert_eq!(chat.messages[0].original, "hi");
        assert_eq!(chat.messages[0].color, team_color(2));
        assert!(chat.messages[0].broadcast, "the host relays team lines");
        // Empty remainder: `if (text == "") return;` — nothing appended.
        let before = chat.messages.len();
        chat.send_with(
            "/p",
            "Belsin",
            &mut tr_core::UnifiedRandom::new(7),
            &mut crate::emotes::EmoteSystem::default(),
            Some(&p),
        );
        assert_eq!(chat.messages.len(), before);
        // Single-player answers the no-team error even with a saved team
        // (`team == 0 || Main.netMode == 0`).
        let mut sp = ChatMonitor::default();
        sp.send_with(
            "/p hi",
            "Belsin",
            &mut tr_core::UnifiedRandom::new(7),
            &mut crate::emotes::EmoteSystem::default(),
            Some(&p),
        );
        assert_eq!(sp.messages[0].text, "You are not in a team!");
        assert_eq!(sp.messages[0].color, COLOR_SERVER_MESSAGE);
        // Team 0 in multiplayer: the same error.
        let mut teamless = crate::player::Player::spawn(&tr_core::World::new("t".into(), 64, 800));
        teamless.team = 0;
        let mut mp = ChatMonitor::default();
        mp.net_mode = 2;
        mp.send_with(
            "/p hi",
            "Belsin",
            &mut tr_core::UnifiedRandom::new(7),
            &mut crate::emotes::EmoteSystem::default(),
            Some(&teamless),
        );
        assert_eq!(mp.messages[0].text, "You are not in a team!");
    }

    /// `EmojiCommand.ProcessOutgoingMessage` (`:53-75`): the raw remainder is
    /// compared untrimmed (`EqualsCommand` only lower-cases), so a trailing or
    /// extra leading space misses; only the numeric branch tolerates spaces.
    #[test]
    fn the_emoji_argument_is_not_trimmed_before_the_name_lookup() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        assert_eq!(resolve_emoji_argument("heart"), Some(0));
        assert_eq!(resolve_emoji_argument("heart "), None);
        assert_eq!(resolve_emoji_argument(" heart"), None);
        assert_eq!(resolve_emoji_argument(" 4"), Some(4));
        let mut chat = ChatMonitor::default();
        let mut emotes = crate::emotes::EmoteSystem::default();
        chat.send_with(
            "/e heart ",
            "Belsin",
            &mut tr_core::UnifiedRandom::new(1),
            &mut emotes,
            None,
        );
        assert!(emotes.bubbles.is_empty(), "'heart ' misses like C#");
        chat.send_with(
            "/e heart",
            "Belsin",
            &mut tr_core::UnifiedRandom::new(1),
            &mut emotes,
            None,
        );
        assert_eq!(emotes.bubbles.last().map(|b| b.emote), Some(0));
    }

    #[test]
    fn the_death_broadcast_uses_the_killme_literal_color() {
        // `Player.KillMe` broadcasts `new Color(225, 25, 25)`
        // (`Player.cs:39301`) — not `ChatColors.Death` (255, 25, 25).
        let mut chat = ChatMonitor::default();
        broadcast_death(&mut chat, "Belsin was slain...");
        assert_eq!(chat.messages[0].text, "Belsin was slain...");
        assert_eq!(chat.messages[0].color, COLOR_DEATH_BROADCAST);
        assert_ne!(chat.messages[0].color, COLOR_DEATH);
    }

    /// `Player.ChatColor()` (`Player.cs:35074-35082`) + `Main.mcColor`/`hcColor`
    /// (`Main.cs:984/986`, XNA's truncating float→byte ctor): the Say
    /// line and its overhead intent both ride the local difficulty colour
    /// (K8-7).
    #[test]
    fn say_and_overhead_use_the_player_difficulty_color() {
        let mut p = crate::player::Player::spawn(&tr_core::World::new("t".into(), 64, 800));
        // Classic: White.
        p.difficulty = 0;
        let mut chat = ChatMonitor::default();
        chat.send_with(
            "hi",
            "Belsin",
            &mut tr_core::UnifiedRandom::new(1),
            &mut crate::emotes::EmoteSystem::default(),
            Some(&p),
        );
        assert_eq!(chat.messages[0].color, [255, 255, 255]);
        assert_eq!(chat.pending_overhead, Some(("hi".to_string(), [255, 255, 255])));
        // Mediumcore: `new Color(1f, 0.6f, 0f)` = (255, 153, 0).
        p.difficulty = 1;
        chat.send_with(
            "hi",
            "Belsin",
            &mut tr_core::UnifiedRandom::new(1),
            &mut crate::emotes::EmoteSystem::default(),
            Some(&p),
        );
        assert_eq!(chat.messages[0].color, COLOR_MEDIUMCORE);
        assert_eq!(chat.messages[0].color, [255, 153, 0]);
        assert_eq!(
            chat.pending_overhead,
            Some(("hi".to_string(), [255, 153, 0]))
        );
        // Hardcore: `new Color(1f, 0.15f, 0.1f)` = (255, 38, 25).
        p.difficulty = 2;
        chat.send_with(
            "hi",
            "Belsin",
            &mut tr_core::UnifiedRandom::new(1),
            &mut crate::emotes::EmoteSystem::default(),
            Some(&p),
        );
        assert_eq!(chat.messages[0].color, COLOR_HARDCORE);
        assert_eq!(chat.messages[0].color, [255, 38, 25]);
        // Journey (3) is the `_ => Color.White` arm.
        p.difficulty = 3;
        chat.send_with(
            "hi",
            "Belsin",
            &mut tr_core::UnifiedRandom::new(1),
            &mut crate::emotes::EmoteSystem::default(),
            Some(&p),
        );
        assert_eq!(chat.messages[0].color, [255, 255, 255]);
    }

    /// The command table has no `Say`/`Party`/`Emote` prefix: only the
    /// localization values `/p` and `/me` exist, so `/party`/`/emote` are
    /// the default Say arm (K8-9). `/me` with no text appends nothing
    /// (K8-10), and `/bossdamage` with no tracked attempt appends nothing
    /// (K8-11).
    #[test]
    fn no_say_party_or_emote_prefix_and_empty_arms_append_nothing() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut chat = ChatMonitor::default();
        chat.send("/party hi", "Belsin", &mut tr_core::UnifiedRandom::new(1), &mut crate::emotes::EmoteSystem::default());
        assert_eq!(chat.messages[0].text, "<Belsin> /party hi");
        chat.send("/emote hi", "Belsin", &mut tr_core::UnifiedRandom::new(1), &mut crate::emotes::EmoteSystem::default());
        assert_eq!(chat.messages[0].text, "<Belsin> /emote hi");
        // `/me` (the real prefix) with no argument is a no-op.
        let before = chat.messages.len();
        chat.send("/me", "Belsin", &mut tr_core::UnifiedRandom::new(1), &mut crate::emotes::EmoteSystem::default());
        assert_eq!(chat.messages.len(), before);
        // `EmoteCommand` with text still prints the third-person line.
        chat.send("/me waves", "Belsin", &mut tr_core::UnifiedRandom::new(1), &mut crate::emotes::EmoteSystem::default());
        assert_eq!(chat.messages[0].text, "*Belsin waves");
        assert_eq!(chat.messages[0].color, [200, 100, 0]);
        // `/bossdamage` with no tracker prints nothing (never the help text);
        // the `NPCDamageTracker` port is deferred (docs/ANALYSIS.md).
        let before = chat.messages.len();
        chat.send("/bossdamage", "Belsin", &mut tr_core::UnifiedRandom::new(1), &mut crate::emotes::EmoteSystem::default());
        assert_eq!(chat.messages.len(), before);
        // The `_`-alias prefixes still work (`/players` = Playing_1).
        chat.send("/players", "Belsin", &mut tr_core::UnifiedRandom::new(1), &mut crate::emotes::EmoteSystem::default());
        assert_eq!(chat.messages[0].text, "Belsin");
    }

    /// `HelpCommand.ComposeMessage` (`HelpCommand.cs:39-64`): one multiline
    /// container, its rows in `Language.FindAll` insertion order — the
    /// `Content.en-US.Game.json:221-233` order (K8-12). At `maxLines = 10`
    /// the last two rows clip.
    #[test]
    fn help_is_one_multiline_container_in_the_localization_order() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut chat = ChatMonitor::default();
        chat.open = true;
        chat.send("/help", "Belsin", &mut tr_core::UnifiedRandom::new(1), &mut crate::emotes::EmoteSystem::default());
        assert_eq!(chat.messages.len(), 1, "one multiline container");
        assert_eq!(chat.messages[0].text.lines().count(), 12);
        chat.prepare_wrap(None, 4000);
        // The 10-row cap keeps the FIRST ten lines (`WordwrapStringSmart`'s
        // `.Take(maxLines)`), bottom-up through the inversed index.
        assert_eq!(chat.messages[0].line_count(), MAX_CHAT_LINES);
        let rows: Vec<String> = chat.visible_lines(true).map(|r| r.text.clone()).collect();
        assert_eq!(rows.len(), MAX_CHAT_LINES);
        // Row 0 is the container's last kept line (index 9 = BossDamage).
        assert_eq!(
            rows[0],
            crate::lang::text("ChatCommandDescription.BossDamage")
        );
        assert_eq!(rows[9], crate::lang::text("ChatCommandDescription.Party"));
    }

    /// The corner-HUD regression: a pushed message joins the always-visible
    /// set immediately — `SetContents` arms `_timeLeft = 600`
    /// (`ChatMessageContainer.cs:33`), so `CanBeShownWhenChatIsClosed`
    /// (`:23`) is true and `DrawChat(false)` draws it at full alpha.
    #[test]
    fn a_new_message_is_corner_visible_with_the_full_timer() {
        let mut chat = ChatMonitor::default();
        chat.send(
            "hello corner",
            "Belsin",
            &mut tr_core::UnifiedRandom::new(1),
            &mut crate::emotes::EmoteSystem::default(),
        );
        assert_eq!(chat.messages[0].time_left, MESSAGE_SHOW_TIME);
        assert!(chat.messages[0].can_be_shown_when_chat_is_closed());
        // The closed-chat draw window carries the line (the HUD reads this
        // iterator — `ui::draw_chat` via `visible_lines(chat.open)`).
        let visible: Vec<_> = chat.visible_lines(false).collect();
        assert_eq!(visible.len(), 1);
        assert_eq!(visible[0].text, "<Belsin> hello corner");
        // The vanilla draw is full-color: the container carries no alpha
        // decay (`RemadeChatMonitor.cs:83` draws `Color` as stored).
        assert_eq!(visible[0].color, [255, 255, 255]);
    }

    /// `ChatMessageContainer.Update` (`:45-52`): one tick per update, the
    /// line stays corner-visible for exactly 600 updates (10 s at 60 Hz),
    /// then the closed chat hides it while the open chat keeps it.
    #[test]
    fn the_corner_visibility_expires_after_600_updates() {
        let mut chat = ChatMonitor::default();
        chat.new_text("fading line", COLOR_DEATH);
        for i in 1..=599 {
            chat.update();
            assert_eq!(chat.messages[0].time_left, MESSAGE_SHOW_TIME - i);
            assert!(
                chat.messages[0].can_be_shown_when_chat_is_closed(),
                "still visible at update {i}"
            );
        }
        assert_eq!(chat.visible_lines(false).count(), 1);
        // The 600th update zeroes the timer — the corner walk hides it.
        chat.update();
        assert_eq!(chat.messages[0].time_left, 0);
        assert!(!chat.messages[0].can_be_shown_when_chat_is_closed());
        assert_eq!(chat.visible_lines(false).count(), 0);
        // The open chat's scrollback is intact (`drawingPlayerChat` bypasses
        // the gate, `RemadeChatMonitor.cs:79`).
        assert_eq!(chat.visible_lines(true).count(), 1);
        // The timer never underflows (`if (_timeLeft > 0)`, `:47`).
        chat.update();
        assert_eq!(chat.messages[0].time_left, 0);
    }

    /// `RemadeChatMonitor.DrawChat` (`:76-97`): the window is `_showCount =
    /// 10` (`:25`), and the closed walk **breaks** at the first expired
    /// container (`:79-82`) — an expired line hides everything behind it,
    /// it is not skipped over.
    #[test]
    fn the_closed_window_breaks_at_the_first_expired_line() {
        let mut chat = ChatMonitor::default();
        // 12 lines, newest first: "line 11" .. "line 0".
        for i in 0..12 {
            chat.new_text(format!("line {i}"), COLOR_DEATH);
        }
        // Open: exactly the 10-line window, newest first.
        let open: Vec<_> = chat.visible_lines(true).map(|l| l.text.clone()).collect();
        assert_eq!(open.len(), SHOW_COUNT);
        assert_eq!(open[0], "line 11");
        assert_eq!(open[9], "line 2");
        // Expire "line 8" (index 3) only: the closed walk draws indices
        // 0..2 then breaks — indices 4+ stay hidden behind the expired row.
        chat.messages[3].time_left = 0;
        let closed: Vec<_> = chat.visible_lines(false).map(|l| l.text.clone()).collect();
        assert_eq!(closed, ["line 11", "line 10", "line 9"]);
        // Expire the newest line: nothing shows in the corner at all.
        chat.messages[0].time_left = 0;
        assert_eq!(chat.visible_lines(false).count(), 0);
        // The open chat still shows its full 10-line window.
        assert_eq!(chat.visible_lines(true).count(), SHOW_COUNT);
    }

    /// A fresh line inserted in front of expired ones re-opens the corner
    /// window up to the first expired row (the same `:79-82` break).
    #[test]
    fn a_fresh_line_shows_even_when_older_lines_expired() {
        let mut chat = ChatMonitor::default();
        chat.new_text("old line", COLOR_DEATH);
        for _ in 0..MESSAGE_SHOW_TIME {
            chat.update();
        }
        assert_eq!(chat.visible_lines(false).count(), 0);
        chat.new_text("new line", COLOR_WORLD);
        let closed: Vec<_> = chat.visible_lines(false).map(|l| l.text.clone()).collect();
        assert_eq!(closed, ["new line"]);
        assert_eq!(chat.messages[0].time_left, MESSAGE_SHOW_TIME);
        // The expired line stays in the scrollback (the 500-line log).
        assert_eq!(chat.messages.len(), 2);
        assert_eq!(chat.visible_lines(true).count(), 2);
    }

    /// `RemadeChatMonitor.Offset`/`ClampMessageIndex` (`:131-168`) +
    /// `Main.DoUpdate_HandleChat` (`Main.cs:18579-18611`): Up moves the window
    /// toward the older lines, Down back, the clamp holds
    /// `len - _showCount`, and closing resets to the newest.
    #[test]
    fn the_scrollback_offset_moves_and_clamps() {
        let mut chat = ChatMonitor::default();
        chat.open = true;
        for i in 0..25 {
            chat.new_text(format!("line {i}"), COLOR_DEATH);
        }
        // Newest first: "line 24" .. "line 0".
        assert_eq!(chat.start_line, 0);
        assert_eq!(chat.visible_lines(true).next().unwrap().text, "line 24");
        chat.offset(1);
        assert_eq!(chat.start_line, 1);
        assert_eq!(chat.visible_lines(true).next().unwrap().text, "line 23");
        chat.offset(5);
        assert_eq!(chat.start_line, 6);
        assert_eq!(chat.visible_lines(true).next().unwrap().text, "line 18");
        // The window still holds exactly `_showCount` rows.
        assert_eq!(chat.visible_lines(true).count(), SHOW_COUNT);
        // The clamp is `len - _showCount` = 15.
        chat.offset(100);
        assert_eq!(chat.start_line, 15);
        assert_eq!(chat.visible_lines(true).next().unwrap().text, "line 9");
        // Down from the clamp, then past the newest end.
        chat.offset(-3);
        assert_eq!(chat.start_line, 12);
        chat.offset(-100);
        assert_eq!(chat.start_line, 0);
        // `ResetOffset` (`:170-173`).
        chat.offset(4);
        chat.reset_offset();
        assert_eq!(chat.start_line, 0);
        // A log shorter than the window never scrolls (`num2 == -1` break).
        let mut short = ChatMonitor::default();
        short.new_text("only", COLOR_DEATH);
        short.offset(7);
        assert_eq!(short.start_line, 0);
    }

    /// `Main.cs:42017-42031`: the blinker toggles every 20 rendered frames
    /// (`DrawPlayerChat`) while the input is open and only then; the fixed
    /// 60 Hz `input_tick` never advances it. Since c22228 the chat shares the
    /// ONE App-wide `Main.instance.textBlinkerCount/State` pair
    /// (`ui::chest::TextBlinker`, `App::text_blinker`), advanced by
    /// `ui::draw_chat` under its `chat.open` gate.
    #[test]
    fn the_text_blinker_toggles_every_twenty_frames_while_open() {
        let mut b = crate::ui::chest::TextBlinker::default();
        for _ in 0..19 {
            b.advance();
        }
        assert!(!b.on, "19 frames show no cursor");
        assert_eq!(b.count, 19);
        b.advance();
        assert!(b.on, "the 20th frame toggles the cursor on");
        assert_eq!(b.count, 0);
        for _ in 0..20 {
            b.advance();
        }
        assert!(!b.on, "the 40th frame toggles it back off");
        // The fixed 60 Hz update does not advance the counter.
        let mut chat = ChatMonitor::default();
        chat.open = true;
        let before = b.count;
        chat.update();
        assert_eq!(b.count, before);
    }

    /// `AchievementTagHandler` (`AchievementTagHandler.cs:18-34`): the
    /// `[a:NAME]` tag renders the achievement's `FriendlyName` (the
    /// `Achievements.<NAME>_Name` row), never the raw code key.
    #[test]
    fn the_achievement_tag_renders_the_friendly_name() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut chat = ChatMonitor::default();
        chat.new_text(
            format!(
                "{}",
                crate::lang::text_args("Achievements.Completed", &["[a:FOUND_GRAVEYARD]".into()])
            ),
            [255, 255, 255],
        );
        let name = crate::lang::text(&crate::ui::achievements::name_key("FOUND_GRAVEYARD"));
        assert_ne!(name, "FOUND_GRAVEYARD");
        assert!(chat.messages[0].text.contains(&name), "{:?}", chat.messages[0].text);
        assert!(!chat.messages[0].text.contains("FOUND_GRAVEYARD"));
        // A malformed/absent tag passes through unchanged.
        chat.new_text("[a:NOT_A_ROW]", COLOR_DEATH);
        assert_eq!(chat.messages[0].text, "NOT_A_ROW");
        chat.new_text("plain [x] text", COLOR_DEATH);
        assert_eq!(chat.messages[0].text, "plain [x] text");
    }

    /// `DoUpdate_HandleChat` (`Main.cs:18635`): an empty Enter never reaches
    /// the command processor, so no name-only "Belsin " line is appended.
    #[test]
    fn an_empty_send_appends_nothing() {
        let mut chat = ChatMonitor::default();
        chat.send(
            "",
            "Belsin",
            &mut tr_core::UnifiedRandom::new(1),
            &mut crate::emotes::EmoteSystem::default(),
        );
        assert!(chat.messages.is_empty());
        assert_eq!(chat.pending_overhead, None);
    }

    /// W4-g23 — the `NewText` cue tail wiring (`Main.cs:66451-66461`): every
    /// append queues exactly one legacy 12 (`:66454`/`:66460`), the drain
    /// empties the queue in append order, and `update` (the timer decay)
    /// queues nothing.
    #[test]
    fn w4_g23_every_new_text_append_queues_one_12_and_the_drain_empties() {
        let mut chat = ChatMonitor::default();
        chat.new_text("first", COLOR_DEATH);
        chat.new_text("second", COLOR_WORLD);
        assert_eq!(chat.take_pending_cues(), vec![12, 12], "one per append");
        assert!(chat.take_pending_cues().is_empty(), "the drain empties");
        // The timer decay is not an append — no cue.
        chat.update();
        assert!(chat.take_pending_cues().is_empty());
        // The send path folds into new_text, so it cues too.
        chat.send(
            "hello",
            "Belsin",
            &mut tr_core::UnifiedRandom::new(1),
            &mut crate::emotes::EmoteSystem::default(),
        );
        assert_eq!(chat.take_pending_cues(), vec![12]);
    }

    /// `Main.ChatLineWidthLimit` (`Main.cs:3035`):
    /// `(int)((float)screenWidth * (1f / UIScale)) - 320`.
    #[test]
    fn the_chat_width_limit_multiplies_by_the_ui_scale_reciprocal() {
        assert_eq!(chat_line_width_limit(1600.0, 1.0), 1280);
        assert_eq!(chat_line_width_limit(1920.0, 1.5), 960);
        // f32 reciprocal multiply, not division: 1920f * (1f / 1.2f) is
        // 1600.0 (limit 1280) while 1920f / 1.2f rounds to 1599.99988 (1279).
        assert_eq!(chat_line_width_limit(1920.0, 1.2), 1280);
        assert_eq!(chat_line_width_limit(473.0, 1.1), 109);
    }

    /// `Main.cs:18618-18625`: the input trims its tail while the measured
    /// width exceeds `ChatLineWidthLimit - 10`, removing `1 + (int)(excess)/100`
    /// UTF-16 units per pass. K8-6.
    #[test]
    fn the_chat_input_trims_to_the_width_limit() {
        let measure = |t: &str| t.chars().count() as f32 * 10.0;
        // 130 limit -> 120 px; 20 chars (200 px) shrink one at a time to 12.
        // `Main.cs:18618` runs the trim only inside `if (text != chatText)` —
        // the port's `text_dirty`. A test edit sets it exactly like a key.
        let mut chat = ChatMonitor::default();
        chat.text = "a".repeat(20);
        chat.text_dirty = true;
        chat.trim_input_width(130, measure);
        assert_eq!(chat.text.chars().count(), 12);
        assert!(!chat.text_dirty, "the trim consumes the dirty flag");
        // Already inside the limit: untouched.
        chat.text = "abc".into();
        chat.text_dirty = true;
        chat.trim_input_width(130, measure);
        assert_eq!(chat.text, "abc");
        // Pathological measure (5000 px on 5 chars): C# computes
        // `num2 = 48`, `length = 5 - 1 - 48 = -44` and calls
        // `Utils.TrimUserString` → `Substring(0, -44)`, which throws
        // ArgumentOutOfRangeException (`Main.cs:18623-18624`,
        // `Utils.cs:3008-3012`). The port's `saturating_sub` clamps keep to 0
        // and empties the line: a deliberate safety deviation (not C# parity),
        // recorded in docs/ANALYSIS.md.
        let huge = |_: &str| 5000.0;
        chat.text = "abcde".into();
        chat.text_dirty = true;
        chat.trim_input_width(130, huge);
        assert!(chat.text.is_empty(), "the saturating clamp empties it");
        // Empty text never loops.
        chat.text.clear();
        chat.text_dirty = true;
        chat.trim_input_width(130, measure);
        assert!(chat.text.is_empty());
    }

    /// `ChatMessageContainer.SetContents` → `Refresh`
    /// (`ChatMessageContainer.cs:27-35`, `:60-77`): `AddNewMessage` wraps a
    /// container immediately at the live `Main.ChatLineWidthLimit` (the
    /// port's draw reports that limit through `prepare_wrap`), so the
    /// `LineCount` is already the wrapped count before any draw.
    #[test]
    fn chat_lines_wrap_at_the_width_limit() {
        let mut chat = ChatMonitor::default();
        chat.open = true;
        // The live `Main.ChatLineWidthLimit` is known once a draw reported
        // it (`prepare_wrap` mirrors `RemadeChatMonitor.Update`); the append
        // then wraps at once.
        chat.prepare_wrap(None, 80);
        chat.new_text("aaaa bbbb cccc", COLOR_DEATH);
        // `SetContents` calls `Refresh` (`ChatMessageContainer.cs:34`):
        // `LineCount` is already 2 right after `AddNewMessage`, no separate
        // prepare pass needed.
        assert_eq!(chat.messages[0].line_count(), 2);
        // `GetSnippetWithInversedIndex` (`ChatMessageContainer.cs:54-58`):
        // row 0 is the LAST wrapped line (the bottom screen row), so the
        // drawn order is bottom-up: "cccc" first, then "aaaa bbbb ".
        let rows: Vec<_> = chat.visible_lines(true).map(|r| r.text.clone()).collect();
        assert_eq!(rows, ["cccc", "aaaa bbbb "]);
        // A wider live limit folds it back to one row.
        chat.prepare_wrap(None, 400);
        assert_eq!(chat.messages[0].line_count(), 1);
        assert_eq!(chat.visible_lines(true).count(), 1);
    }

    /// `ChatMessageContainer.Refresh` (`ChatMessageContainer.cs:60-77`): a
    /// fixed `_widthLimitInPixels` (not `-1`) wraps at `SetContents` without
    /// consulting the live `Main.ChatLineWidthLimit` (`:65-69`), so even a
    /// container added before the first draw carries its wrapped rows.
    #[test]
    fn a_fixed_width_container_wraps_immediately_on_add() {
        let mut chat = ChatMonitor::default();
        chat.open = true;
        chat.new_text_with_limit("aaaa bbbb cccc", COLOR_DEATH, 80);
        assert_eq!(chat.messages[0].line_count(), 2);
        let rows: Vec<_> = chat.visible_lines(true).map(|r| r.text.clone()).collect();
        assert_eq!(rows, ["cccc", "aaaa bbbb "]);
        // `OnWidthLimitChanged` invalidates only `-1` containers (`:37-43`),
        // so a live-width draw pass leaves the fixed width untouched.
        chat.prepare_wrap(None, 400);
        assert_eq!(chat.messages[0].line_count(), 2);
    }

    /// `ChatMessageContainer.SetContents(... , 10)` (`:70`): the wrap caps at
    /// ten rows even when the text needs more.
    #[test]
    fn a_container_wraps_into_at_most_ten_rows() {
        let mut chat = ChatMonitor::default();
        chat.new_text("word ".repeat(50), COLOR_DEATH);
        chat.prepare_wrap(None, 40);
        assert_eq!(chat.messages[0].line_count(), MAX_CHAT_LINES);
        assert_eq!(chat.visible_lines(true).count(), MAX_CHAT_LINES);
    }

    /// `RemadeChatMonitor.DrawChat` (`:55-97`): `_showCount` is a **line**
    /// window — wrapped containers contribute their rows, so three long
    /// messages fill the ten-row window. The rows are bottom-up
    /// (`GetSnippetWithInversedIndex`, `ChatMessageContainer.cs:54-58`).
    #[test]
    fn the_window_counts_lines_not_messages() {
        let mut chat = ChatMonitor::default();
        chat.open = true;
        for i in 0..3 {
            chat.new_text(format!("message {i} has several wrapping words in it"), COLOR_DEATH);
        }
        chat.prepare_wrap(None, 80);
        assert!(chat.total_lines() > SHOW_COUNT, "each message wraps");
        let shown: Vec<_> = chat.visible_lines(true).map(|r| r.text.clone()).collect();
        assert_eq!(shown.len(), SHOW_COUNT);
        // Bottom row first: the newest container's OWN last wrapped line is
        // row 0, then its earlier lines upward, then the older containers.
        let newest: Vec<String> = chat.messages[0].lines.iter().rev().cloned().collect();
        assert_eq!(&shown[..newest.len()], &newest[..], "newest container bottom-up");
        let second: Vec<String> = chat.messages[1].lines.iter().rev().cloned().collect();
        let take = (SHOW_COUNT - newest.len()).min(second.len());
        assert_eq!(
            &shown[newest.len()..newest.len() + take],
            &second[..take],
            "the next container follows upward"
        );
    }

    /// `RemadeChatMonitor.DrawChat`'s skip walk (`:57-70`) indexes the
    /// **inversed** row: `_startChatLine = 1` drops the newest container's
    /// bottom (last) line, not its top line.
    #[test]
    fn scrollback_hides_the_bottom_line_first() {
        let mut chat = ChatMonitor::default();
        chat.open = true;
        // A unique last word per message so the bottom-line check cannot
        // collide with an older container's row.
        for i in 0..8 {
            chat.new_text(
                format!("message {i} several wrapping token{i}"),
                COLOR_DEATH,
            );
        }
        chat.prepare_wrap(None, 80);
        assert!(chat.total_lines() > SHOW_COUNT + 1);
        // Set the line offset directly (the clamp allows it for this log).
        chat.start_line = 1;
        let shown: Vec<_> = chat.visible_lines(true).map(|r| r.text.clone()).collect();
        let newest = &chat.messages[0].lines;
        assert_eq!(shown[0], newest[newest.len() - 2], "second-to-last line");
        assert!(
            !shown.contains(newest.last().unwrap()),
            "the newest bottom line is hidden"
        );
    }

    /// `RemadeChatMonitor.ClampMessageIndex` (`:137-168`) walks lines: the
    /// offset clamp is `total_lines - _showCount`.
    #[test]
    fn the_scrollback_offsets_lines() {
        let mut chat = ChatMonitor::default();
        chat.open = true;
        for i in 0..3 {
            chat.new_text(format!("message {i} has several wrapping words in it"), COLOR_DEATH);
        }
        chat.prepare_wrap(None, 80);
        let total = chat.total_lines();
        chat.offset(1000);
        assert_eq!(chat.start_line, total - SHOW_COUNT);
        chat.offset(-1000);
        assert_eq!(chat.start_line, 0);
    }

    // -- K8-16/K8-17: the ChatManager snippet system -----------------------

    /// `ColorTagHandler.Parse` (`ColorTagHandler.cs:9-19`): `[c/HEX:text]`
    /// paints `text` with the RGB bytes from the hex options, and an
    /// unparsable option keeps the default White `TextSnippet(text)`.
    #[test]
    fn the_color_tag_paints_its_span_and_rejects_bad_hex() {
        let mut chat = ChatMonitor::default();
        chat.new_text("[c/FFAF00:warning]", COLOR_WORLD);
        assert_eq!(chat.messages[0].text, "warning");
        assert_eq!(chat.messages[0].spans.len(), 1);
        assert_eq!(chat.messages[0].spans[0].text, "warning");
        assert_eq!(chat.messages[0].spans[0].color, [255, 175, 0]);
        // `new TextSnippet(text)` default = White, not the base colour.
        chat.new_text("[c/NOTHEX:oops]", COLOR_WORLD);
        assert_eq!(chat.messages[0].spans[0].text, "oops");
        assert_eq!(chat.messages[0].spans[0].color, [255, 255, 255]);
    }

    /// `NameTagHandler.Parse` (`NameTagHandler.cs:7-11`): the tag renders as
    /// `<text>` in the base colour and unescapes the bracket pair.
    #[test]
    fn the_name_tag_wraps_in_angle_brackets() {
        let mut chat = ChatMonitor::default();
        chat.new_text("[n:Belsin] hello", COLOR_DEATH);
        assert_eq!(chat.messages[0].text, "<Belsin> hello");
        assert_eq!(chat.messages[0].spans[0].text, "<Belsin>");
        assert_eq!(chat.messages[0].spans[0].color, COLOR_DEATH);
        chat.new_text("[n:a\\[b\\]] x", COLOR_DEATH);
        assert_eq!(chat.messages[0].text, "<a[b]> x");
    }

    /// `AchievementTagHandler.Parse` (`:15`, `:28-35`): a known achievement
    /// is a LightBlue snippet, an unknown one is the default-White text.
    #[test]
    fn the_achievement_tag_uses_the_light_blue_snippet() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut chat = ChatMonitor::default();
        chat.new_text("[a:FOUND_GRAVEYARD]", COLOR_DEATH);
        let name = crate::lang::text(&crate::ui::achievements::name_key("FOUND_GRAVEYARD"));
        assert_eq!(chat.messages[0].text, name);
        assert_eq!(chat.messages[0].spans[0].text, name);
        assert_eq!(chat.messages[0].spans[0].color, COLOR_ACHIEVEMENT);
        assert_eq!(
            chat.messages[0].spans[0].kind,
            ChatSnippetKind::Achievement
        );
        chat.new_text("[a:NOT_A_ROW]", COLOR_DEATH);
        assert_eq!(chat.messages[0].spans[0].text, "NOT_A_ROW");
        assert_eq!(chat.messages[0].spans[0].color, [255, 255, 255]);
    }

    /// `ItemTagHandler.Parse` (`ItemTagHandler.cs:58-108`): the tag becomes
    /// the `[AffixName]` item name with the rarity tint, the `/s` option the
    /// stack suffix; an unknown id is the default-White text.
    #[test]
    fn the_item_tag_renders_the_item_name_and_stack() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut chat = ChatMonitor::default();
        chat.new_text("[i:2]", COLOR_DEATH);
        // Item 2 = Dirt Block, rarity 0 -> the fallback White.
        assert_eq!(chat.messages[0].text, "[Dirt Block]");
        assert_eq!(chat.messages[0].spans[0].kind, ChatSnippetKind::Item);
        assert!(chat.messages[0].spans[0].delete_whole);
        chat.new_text("[i/s5:2]", COLOR_DEATH);
        assert_eq!(chat.messages[0].text, "[Dirt Block (5)]");
        // `item.type <= 0` (`:63-66`) keeps the raw text in White.
        chat.new_text("[i:99999]", COLOR_DEATH);
        assert_eq!(chat.messages[0].spans[0].text, "99999");
        assert_eq!(chat.messages[0].spans[0].color, [255, 255, 255]);
    }

    /// A10-0017 — `ItemTagHandler.cs:59` (`item.SetDefaults`) + `:18`
    /// (`ItemRarity.GetColor(item.rare)`): the `[i:112]` snippet colour reads
    /// the variant-layered row, so a Remix world's Stronger Flower of Fire
    /// (rare 6) is purple instead of the base rare-3 orange.
    #[test]
    fn a10_0017_item_tag_color_reads_variant_rarity() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let _variants = crate::registry::TestVariantGuard::new();
        let base = parse_message("[i:112]", COLOR_DEATH);
        assert_eq!(base[0].color, COLOR_RARITY_ORANGE);
        crate::registry::install_variant_flags(crate::variants::SeedFlags {
            remix_world: true,
            ..crate::variants::SeedFlags::none()
        });
        let remix = parse_message("[i:112]", COLOR_DEATH);
        assert_eq!(remix[0].text, base[0].text);
        assert_eq!(remix[0].color, COLOR_RARITY_PURPLE);
    }

    /// `ItemTagHandler.GenerateTag` (`ItemTagHandler.cs:100-115`) and
    /// `ChatManager.AddChatText` (`ChatManager.cs:118-128`, F5).
    #[test]
    fn the_item_tag_round_trips_and_add_chat_text_gates_on_width() {
        assert_eq!(item_tag(2, 0, 1), "[i:2]");
        assert_eq!(item_tag(2, 0, 5), "[i/s5:2]");
        assert_eq!(item_tag(2, 3, 5), "[i/p3,s5:2]");
        // Dirt Block (2) is not prefixable: `Item.Prefix` leaves prefix 0
        // (`Item.cs:509-512`); Iron Broadsword (4) takes prefix 3.
        let item = item_from_tag("[i/p3,s5:2]").unwrap();
        assert_eq!((item.kind, item.prefix, item.count), (2, 0, 5));
        let sword = item_from_tag("[i/p3,s5:4]").unwrap();
        assert_eq!((sword.kind, sword.prefix, sword.count), (4, 3, 5));
        let mut chat = ChatMonitor::default();
        chat.open = true;
        let measure = |t: &str| t.chars().count() as f32;
        assert!(chat.add_chat_text("[i:2]", 200, measure));
        assert!(chat.text.ends_with("[i:2]"));
        assert!(!chat.add_chat_text("[i:2]", 20, measure), "width limit refuses");
    }

    /// `ItemTagHandler.Parse` → `item.Prefix((byte)clamp)` (`ItemTagHandler.cs:90`,
    /// `Item.cs:498-613`): the `p` option rides the exact `Item.Prefix` roll —
    /// no draw on a non-prefixable kind, and a rejected prefix
    /// (`TryGetPrefixStatMultipliersForItem` false, `:558-562`) rerolls through
    /// `Next(4)` / `RollAPrefix` (`:538-549`, `:1134-1143`) on the live stream.
    #[test]
    fn the_item_prefix_option_rerolls_on_the_live_rng() {
        use crate::prefix::PrefixRandom;
        struct SeqRng {
            next: std::collections::VecDeque<i32>,
            draws: usize,
        }
        impl PrefixRandom for SeqRng {
            fn next_max(&mut self, max: i32) -> i32 {
                self.draws += 1;
                let v = self.next.pop_front().unwrap_or(0);
                assert!(v < max, "scripted draw {v} >= max {max}");
                v
            }
        }
        let seq = |vals: &[i32]| SeqRng {
            next: vals.iter().copied().collect(),
            draws: 0,
        };
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        // Dirt Block (2): `CanHavePrefixes` false -> prefix 0, no draw.
        let mut rng = seq(&[1, 5]);
        let dirt = item_from_tag_rng("[i/p3,s5:2]", &mut rng).unwrap();
        assert_eq!((dirt.kind, dirt.prefix, dirt.count), (2, 0, 5));
        assert_eq!(rng.draws, 0);
        // Iron Broadsword (4), prefix 26: the 0.85 mana multiplier on 0 mana is
        // invisible -> rejected; `Next(4)` = 1 keeps the reroll, `Next(40)` = 5
        // -> `PREFIXES_FOR_SWORDS[5]` = 6.
        let sword = item_from_tag_rng("[i/p26:4]", &mut rng).unwrap();
        assert_eq!((sword.kind, sword.prefix), (4, 6));
        assert_eq!(rng.draws, 2);
        // `Next(4) == 0` ends the reroll at no prefix (`Item.cs:538-541`).
        let mut zero = seq(&[0]);
        let none = item_from_tag_rng("[i/p26:4]", &mut zero).unwrap();
        assert_eq!(none.prefix, 0);
        assert_eq!(zero.draws, 1);
        // The span name/rarity come from the resolved prefix, not the tag's.
        let mut span_rng = seq(&[1, 5]);
        let spans = parse_message_rng("[i/p26:4]", [255, 255, 255], &mut span_rng);
        assert_eq!(spans[0].kind, ChatSnippetKind::Item);
        assert_eq!(span_rng.draws, 2);
        let name = crate::lang::prefixed_item_name(4, 6);
        assert_eq!(spans[0].text, format!("[{name}]"));
    }

    /// `GlyphTagHandler.Parse` (`GlyphTagHandler.cs:15-61`, `:267-278`): an
    /// index below 26 is a `GlyphSnippet` carrying the C# canonical text
    /// (`[g:N]`/`[gx:N]`/`[gp:N]`/`[gn:N]`) and the tag's ForcedStyle; a bad
    /// index stays plain text with the whole tag as `TextOriginal`.
    #[test]
    fn the_glyph_tag_becomes_a_glyph_snippet_only_below_26() {
        let mut chat = ChatMonitor::default();
        chat.new_text("[g:0]", COLOR_DEATH);
        assert_eq!(
            chat.messages[0].spans[0].kind,
            ChatSnippetKind::Glyph { index: 0, style: None }
        );
        assert_eq!(chat.messages[0].spans[0].text, "[g:0]");
        assert!(chat.messages[0].spans[0].delete_whole);
        assert_eq!(chat.messages[0].spans[0].text_original, "[g:0]");
        chat.new_text("[g:30]", COLOR_DEATH);
        assert_eq!(chat.messages[0].spans[0].text, "30");
        assert_eq!(chat.messages[0].spans[0].kind, ChatSnippetKind::Text);
        // c4599/c4603: gx/gp/gn keep ForcedStyle 0/1/2 and their own Text.
        let spans = parse_message("[gx:1][gp:2][gn:3]", [255, 255, 255]);
        assert_eq!(
            spans[0].kind,
            ChatSnippetKind::Glyph { index: 1, style: Some(0) }
        );
        assert_eq!(spans[0].text, "[gx:1]");
        assert_eq!(
            spans[1].kind,
            ChatSnippetKind::Glyph { index: 2, style: Some(1) }
        );
        assert_eq!(spans[1].text, "[gp:2]");
        assert_eq!(
            spans[2].kind,
            ChatSnippetKind::Glyph { index: 3, style: Some(2) }
        );
        assert_eq!(spans[2].text, "[gn:3]");
    }

    /// `Main.GetInputText`'s whole-tag backspace (`Main.cs:20388-20392`): an
    /// ending `[i:…]`/`[g:…]` tag drops as a unit, a plain tail trims one
    /// character (L3-20).
    #[test]
    fn the_chat_backspace_drops_whole_item_and_glyph_tags() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut text = String::from("hello [i:2]");
        delete_last_token(&mut text);
        assert_eq!(text, "hello ");
        let mut text = String::from("x[g:0]");
        delete_last_token(&mut text);
        assert_eq!(text, "x");
        let mut text = String::from("abc");
        delete_last_token(&mut text);
        assert_eq!(text, "ab");
        let mut empty = String::new();
        delete_last_token(&mut empty);
        assert_eq!(empty, "");
    }

    /// `ChatManager.ParseMessage` (`:84-116`): an unregistered tag keeps its
    /// text in the base colour, and the escaped `\]` inside a match unescapes
    /// (`:98`).
    #[test]
    fn unknown_tags_keep_the_base_color_and_escaped_brackets_unescape() {
        let mut chat = ChatMonitor::default();
        chat.new_text("[zzz:text]", COLOR_DEATH);
        assert_eq!(chat.messages[0].spans[0].text, "text");
        assert_eq!(chat.messages[0].spans[0].color, COLOR_DEATH);
        chat.new_text("[c/00FF00:a \\] b]", COLOR_DEATH);
        assert_eq!(chat.messages[0].text, "a ] b");
        assert_eq!(chat.messages[0].spans[0].color, [0, 255, 0]);
    }

    /// The snippet-aware `LayoutSnippets` keeps each span's colour on every
    /// wrapped row (K8-17); a plain line still wraps exactly like
    /// `WordwrapStringSmart`.
    #[test]
    fn wrapped_spans_keep_their_colors() {
        let mut chat = ChatMonitor::default();
        chat.open = true;
        chat.new_text("[c/FF0000:aaaa bbbb cccc]", COLOR_DEATH);
        chat.prepare_wrap(None, 80);
        assert_eq!(chat.messages[0].line_count(), 2);
        let rows: Vec<_> = chat.visible_lines(true).collect();
        assert_eq!(rows.len(), 2);
        for row in &rows {
            assert_eq!(row.spans.len(), 1);
            assert_eq!(row.spans[0].color, [255, 0, 0]);
        }
        assert_eq!(rows[0].text, "cccc");
        assert_eq!(rows[1].text, "aaaa bbbb ");
    }

    /// c4598 — `ChatManager.ParseMessage` (`ChatManager.cs:103-107`)
    /// overwrites `TextOriginal` with the whole regex match after the handler
    /// `Parse`, even when a failed item/glyph parse returns a plain snippet.
    #[test]
    fn failed_item_and_glyph_tags_keep_the_whole_tag_as_text_original() {
        let spans = parse_message("[i:0][i:abc][g:99]", [255, 255, 255]);
        assert_eq!(spans[0].text, "0");
        assert_eq!(spans[0].text_original, "[i:0]");
        assert_eq!(spans[1].text, "abc");
        assert_eq!(spans[1].text_original, "[i:abc]");
        assert_eq!(spans[2].text, "99");
        assert_eq!(spans[2].text_original, "[g:99]");
        assert_eq!(spans[2].kind, ChatSnippetKind::Text);
    }

    /// c4601 — `AchievementTagHandler.Parse` (`:30-35`) resolves only the
    /// registered achievements (`Main.Achievements.GetAchievement`), not the
    /// orphan `Achievements.*_Name` localisation rows.
    #[test]
    fn unregistered_achievement_names_stay_plain_text() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        assert!(
            !crate::achievements_data::ROWS
                .iter()
                .any(|r| r.name == "BEHIND_THE_MASK")
        );
        let orphan = parse_message("[a:BEHIND_THE_MASK]", [255, 255, 255]);
        assert_eq!(orphan[0].kind, ChatSnippetKind::Text);
        assert_eq!(orphan[0].text, "BEHIND_THE_MASK");
        assert_eq!(orphan[0].color, [255, 255, 255]);
        let known = parse_message("[a:TIMBER]", [255, 255, 255]);
        assert_eq!(known[0].kind, ChatSnippetKind::Achievement);
        assert_eq!(known[0].color, COLOR_ACHIEVEMENT);
    }

    /// c4605-c4608 — `ChatManager.LayoutSnippets` (`ChatManager.cs:142`):
    /// the atomic wrap gate is `maxWidth >= 0f`, so at a 0 px limit each
    /// 24/26 px item/glyph box moves to its own (later) row.
    #[test]
    fn atomic_boxes_wrap_at_a_zero_width_limit() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let spans = parse_message("[i:2][i:2]", [255, 255, 255]);
        let rows =
            layout_snippets(None, &spans, 0.0, MAX_CHAT_LINES, crate::lang::active_culture());
        assert!(rows[0].is_empty(), "the first box wraps off row 0");
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[1].len(), 1);
        assert_eq!(rows[2].len(), 1);
    }

    /// c4609/c4610 — `ChatManager.LayoutSnippets` (`ChatManager.cs:153`)
    /// passes the pen X as `CreateWrappedText`'s `firstLineOffset` with the
    /// full `maxWidth`: a word that does not fit after the prefix moves
    /// whole to the next row (no hyphen on the same row), and a filled row
    /// (x == maxWidth) rolls the next span over.
    #[test]
    fn pen_offset_moves_the_next_word_to_the_next_row() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        // The bitmap fallback is 8 px/char: 8 chars = 64 px, limit 80.
        let mut chat = ChatMonitor::default();
        chat.open = true;
        chat.new_text("[c/FF0000:aaaaaaaa]hello", COLOR_DEATH);
        chat.prepare_wrap(None, 80);
        assert_eq!(chat.messages[0].line_count(), 2);
        let rows: Vec<_> = chat.visible_lines(true).collect();
        assert_eq!(rows[0].text, "hello");
        assert_eq!(rows[1].text, "aaaaaaaa");
        // 10 chars fill the 80 px row exactly; the next span starts a new row.
        let mut chat = ChatMonitor::default();
        chat.open = true;
        chat.new_text("[c/FF0000:aaaaaaaaaa]bb", COLOR_DEATH);
        chat.prepare_wrap(None, 80);
        assert_eq!(chat.messages[0].line_count(), 2);
        let rows: Vec<_> = chat.visible_lines(true).collect();
        assert_eq!(rows[0].text, "bb");
        assert_eq!(rows[1].text, "aaaaaaaaaa");
    }

    /// `Main.cs:18601-18610`: the scroll is a **per-update** poll of the held
    /// keys, Up winning over Down; the OS repeat path never advances it
    /// (K8-13b).
    #[test]
    fn the_chat_scroll_polls_held_arrows_every_update() {
        let mut chat = ChatMonitor::default();
        chat.open = true;
        for i in 0..20 {
            chat.new_text(format!("line {i}"), COLOR_DEATH);
        }
        chat.scroll_up_held = true;
        chat.update();
        assert_eq!(chat.start_line, 1);
        chat.update();
        assert_eq!(chat.start_line, 2);
        // Up's `if` wins over Down's `else if`.
        chat.scroll_down_held = true;
        chat.update();
        assert_eq!(chat.start_line, 3);
        chat.scroll_up_held = false;
        chat.update();
        assert_eq!(chat.start_line, 2);
        // Closed: `Main.cs:18594-18598` resets the offset every update.
        chat.open = false;
        chat.update();
        assert_eq!(chat.start_line, 0);
    }

    /// `Main.GetInputText`'s Backspace machine (`Main.cs:20369-20392`;
    /// `GetInputText` starts at `:20290`): the press edge trims once, then
    /// the held counter fires every `round(rate)` updates (the first fire
    /// after 16 held updates).
    #[test]
    fn the_chat_backspace_repeat_is_polled_per_update() {
        let mut chat = ChatMonitor::default();
        chat.open = true;
        chat.text = "abcdef".into();
        assert!(chat.backspace_press());
        assert_eq!(chat.text, "abcde");
        // The same-frame input_tick is the C# press frame's `else` arm
        // (rate 7 / count 15, no held&&old decrement); the countdown starts
        // on the next update.
        chat.update();
        assert_eq!(chat.text, "abcde", "press frame never counts down");
        // 15 held updates only count the 15-frame seed down.
        for _ in 0..15 {
            chat.update();
        }
        assert_eq!(chat.text, "abcde", "no repeat yet");
        // The 16th held update fires one repeat at `round(6.2) = 6`.
        chat.update();
        assert_eq!(chat.text, "abcd");
        // A repeat change is one sound 12 (`Main.cs:18627-18630`), queued for
        // the frame drain; the press-edge sound is played directly by the
        // event loop's Backspace arm (`app/loop.rs`, `audio.play("Menu_Tick")`
        // -> 12 at `audio.rs`), so it never goes through `pending_cues`.
        assert_eq!(chat.take_pending_cues(), vec![12]);
        // Releasing resets rate 7 / count 15 and never trims (`:20383-20387`).
        chat.backspace_held = false;
        chat.update();
        assert_eq!(chat.text, "abcd");
    }

    /// c0533 — `ItemTagHandler.Parse` (`ItemTagHandler.cs:54-98`) +
    /// `ChatInitializer.cs:12` (`i`/`item`) + `ChatManager.GetHandler`
    /// (`ChatManager.cs:67-75`, lowercase): `item_from_tag` reads the raw
    /// `TextOriginal` tag through the same regex scan as `parse_message`,
    /// takes the `item` alias and any tag case, accepts `x` as the stack
    /// option, skips an unparsable option (`int.TryParse` guards at
    /// `:80`/`:88`) and clamps stack to `1..=maxStack` and prefix to
    /// `0..=PrefixID.Count`.
    #[test]
    fn item_from_tag_repeats_item_tag_handler_parse() {
        let plain = |tag: &str| {
            let item = item_from_tag(tag).unwrap_or_else(|| panic!("{tag} should parse"));
            (item.kind, item.count, item.prefix)
        };
        assert_eq!(plain("[i:2]"), (2, 1, 0));
        // `ChatInitializer.cs:12` registers `item` as the alias; the handler
        // lookup lowercases the tag (`ChatManager.cs:69`).
        assert_eq!(plain("[item:2]"), (2, 1, 0));
        assert_eq!(plain("[I:2]"), (2, 1, 0));
        assert_eq!(plain("[ITEM:2]"), (2, 1, 0));
        // `s` and `x` are the same stack option (`ItemTagHandler.cs:77-84`).
        assert_eq!(plain("[i/x7:2]"), (2, 7, 0));
        // Dirt Block (2) cannot roll prefixes (`Item.cs:509-512`): prefix
        // stays 0; Iron Broadsword (4) takes prefix 3 (12 * 1.05 -> 13).
        assert_eq!(plain("[i/p3,s5:2]"), (2, 5, 0));
        assert_eq!(plain("[i/p3,x7:2]"), (2, 7, 0));
        assert_eq!(plain("[i/p3,s5:4]"), (4, 5, 3));
        // The C# regex (`ChatManager.cs:21`) requires the `/` before the
        // options group — `[i,s5:2]` is not a tag at all. Empty parts are
        // still skipped inside a real options list (`:78-82`).
        assert!(
            item_from_tag("[i,s5:2]").is_none(),
            "options need the `/` separator (ChatManager.cs:21)"
        );
        assert_eq!(plain("[i/s5,,:2]"), (2, 5, 0));
        assert_eq!(plain("[i/sabc,pzz,x4:2]"), (2, 4, 0));
        // `Utils.Clamp(result3, 1, item.maxStack)` and
        // `Utils.Clamp(result2, 0, PrefixID.Count)` (`:82`/`:90`).
        assert_eq!(plain("[i/s0:2]"), (2, 1, 0));
        assert_eq!(plain("[i/s-5:2]"), (2, 1, 0));
        assert_eq!(plain("[i/s99999:2]"), (2, 9999, 0));
        assert_eq!(plain("[i/p-5:2]"), (2, 1, 0));
        // Clamp(999, 0, 98) = 98: the identity multipliers pass on a
        // prefixable kind, a non-prefixable kind still stays 0.
        assert_eq!(
            plain("[i/p999:4]"),
            (4, 1, crate::prefix_id::PREFIX_COUNT as u16)
        );
        assert_eq!(plain("[i/p999:2]"), (2, 1, 0));
        // `Item.netDefaults` (`Item.cs:1206-1362`): -1 -> 3521, -19 -> 3764,
        // -48 -> 3480; -49 has no case and leaves the air item (type 0).
        assert_eq!(plain("[i:-1]"), (3521, 1, 0));
        assert_eq!(plain("[i:-19]"), (3764, 1, 0));
        assert_eq!(plain("[i:-48]"), (3480, 1, 0));
        assert!(item_from_tag("[i:-49]").is_none());
        // `item.type <= 0` (`:61-64`): an unknown or non-numeric id is not
        // an item snippet, and the tag must be the whole match.
        assert!(item_from_tag("[i:0]").is_none());
        assert!(item_from_tag("[i:99999]").is_none());
        assert!(item_from_tag("[i:abc]").is_none());
        assert!(item_from_tag("[i:2").is_none());
        assert!(item_from_tag("[i:2]tail").is_none());
        assert!(item_from_tag("[n:2]").is_none());
    }

    /// c0533/c4646 — `AchievementTagHandler.AchievementSnippet` stores the
    /// resolved achievement and its `OnClick` (`AchievementTagHandler.cs:21-25`)
    /// runs `OpenAchievementsAndGoto`; `ChatInitializer.cs:14` registers `a`
    /// and `achievement`, and `ChatManager.GetHandler` (`ChatManager.cs:67-75`)
    /// lowercases the tag. `ChatManager.Regexes.Format` (`ChatManager.cs:21`)
    /// caps the tag at `[a-zA-Z]{1,10}`, and `find_tag` enforces the same
    /// cap, so the 11-letter `achievement` alias is unreachable through
    /// `ParseMessage`; only `a`/`A` snippets reach `achievement_from_tag`.
    /// The permissive helper still accepts both spellings in any case (with
    /// an optional ignored `/options` group, `:21`).
    #[test]
    fn achievement_from_tag_accepts_both_spellings_in_any_case() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        assert_eq!(
            achievement_from_tag("[a:FOUND_GRAVEYARD]"),
            Some("FOUND_GRAVEYARD")
        );
        assert_eq!(
            achievement_from_tag("[A:FOUND_GRAVEYARD]"),
            Some("FOUND_GRAVEYARD")
        );
        assert_eq!(
            achievement_from_tag("[achievement:FOUND_GRAVEYARD]"),
            Some("FOUND_GRAVEYARD")
        );
        assert_eq!(
            achievement_from_tag("[Achievement:FOUND_GRAVEYARD]"),
            Some("FOUND_GRAVEYARD")
        );
        // The 11-letter alias never matches `Regexes.Format`:
        // `parse_message` leaves the whole tag as plain text, so no click
        // path can hand it to `achievement_from_tag`.
        let raw = parse_message("[achievement:FOUND_GRAVEYARD]", [255, 255, 255]);
        assert_eq!(raw.len(), 1);
        assert_eq!(raw[0].kind, ChatSnippetKind::Text);
        assert_eq!(raw[0].text, "[achievement:FOUND_GRAVEYARD]");
        assert_eq!(achievement_from_tag("[a/x:TIMBER]"), Some("TIMBER"));
        assert_eq!(achievement_from_tag("[a:]"), None);
        assert_eq!(achievement_from_tag("[n:Belsin]"), None);
        assert_eq!(achievement_from_tag("plain text"), None);
        // The `[A:…]` tag the regex scan actually produces is an
        // Achievement span whose raw tag now resolves for the click.
        let spans = parse_message("[A:FOUND_GRAVEYARD]", [255, 255, 255]);
        assert_eq!(spans[0].kind, ChatSnippetKind::Achievement);
        assert_eq!(
            achievement_from_tag(&spans[0].text_original),
            Some("FOUND_GRAVEYARD")
        );
    }

    /// c0534 — `ItemTagHandler.ItemSnippet.UniqueDraw` (`ItemTagHandler.cs:35-51`)
    /// returns `size = new Vector2(32f) * (1 * 0.75f)` = a 24 px atomic box;
    /// `ChatManager.LayoutSnippets` (`ChatManager.cs:140-149`) positions it
    /// at `pos.X` and wraps the whole box when `pos.X + size.X > maxWidth`,
    /// never flowing the `[AffixName]` text through `CreateWrappedText`.
    #[test]
    fn item_spans_wrap_as_atomic_24px_boxes() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut chat = ChatMonitor::default();
        chat.open = true;
        chat.new_text("[i:2][i:2]", COLOR_DEATH);
        // 30 px holds one 24 px icon per row; the second wraps whole.
        chat.prepare_wrap(None, 30);
        assert_eq!(chat.messages[0].line_count(), 2);
        let rows: Vec<_> = chat.visible_lines(true).collect();
        assert_eq!(rows[0].text, "[Dirt Block]");
        assert_eq!(rows[0].spans.len(), 1);
        assert_eq!(rows[0].spans[0].kind, ChatSnippetKind::Item);
        assert_eq!(rows[1].text, "[Dirt Block]");
        assert_eq!(rows[1].spans.len(), 1);
        // 48 px = 2 * 24 fits both icons on one row.
        chat.prepare_wrap(None, 48);
        assert_eq!(chat.messages[0].line_count(), 1);
        assert_eq!(chat.messages[0].spans.len(), 2);
        assert_eq!(chat.visible_lines(true).next().unwrap().text, "[Dirt Block][Dirt Block]");
    }

    /// c0536 — `RockPaperScissorsCommand.ProcessOutgoingMessage`
    /// (`RockPaperScissorsCommand.cs:22-23`) and
    /// `EmojiCommand.ProcessOutgoingMessage` (`EmojiCommand.cs:80-81`) call
    /// `EmoteBubble.CheckForNPCsToReactToEmoteBubble(num, Main.LocalPlayer)`
    /// right after the local `NewBubble`. The monitor records the bubble's
    /// emote id in `pending_npc_emote_react` for the frame loop to drain; a
    /// non-emote command — or the dead-player silence gate (`:12-16`/`:46-49`)
    /// — leaves no intent.
    #[test]
    fn local_rps_and_emoji_record_the_npc_reaction_intent() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut chat = ChatMonitor::default();
        let mut emotes = crate::emotes::EmoteSystem::default();
        let mut rng = tr_core::UnifiedRandom::new(7);
        chat.execute_command_with_deaths("RPS", "", "Belsin", &mut rng, &mut emotes, None, None);
        let pick = chat
            .pending_npc_emote_react
            .expect("`/rps` arms the NPC reaction");
        assert!(
            [36, 37, 38].contains(&pick),
            "RPS pick {pick} must be RPSScissors/RPSRock/RPSPaper"
        );
        assert_eq!(emotes.bubbles.last().map(|b| b.emote), Some(pick));
        // The intent belongs to that one command.
        chat.execute_command_with_deaths("Roll", "", "Belsin", &mut rng, &mut emotes, None, None);
        assert_eq!(chat.pending_npc_emote_react, None);
        // `/emoji` resolves the argument and records its emote id.
        chat.execute_command_with_deaths(
            "Emoji",
            "heart",
            "Belsin",
            &mut rng,
            &mut emotes,
            None,
            None,
        );
        assert_eq!(chat.pending_npc_emote_react, Some(0));
        assert_eq!(emotes.bubbles.last().map(|b| b.emote), Some(0));
        // A dead player is silenced (`:46-49`) and clears any stale intent.
        let mut dead = crate::player::Player::spawn(&tr_core::World::new("t".into(), 64, 800));
        dead.dead = true;
        let mut chat2 = ChatMonitor::default();
        chat2.pending_npc_emote_react = Some(99);
        chat2.execute_command_with_deaths(
            "Emoji",
            "heart",
            "Belsin",
            &mut rng,
            &mut emotes,
            Some(&dead),
            None,
        );
        assert_eq!(chat2.pending_npc_emote_react, None);
    }

    /// c0537 — `ListPlayersCommand.ProcessIncomingMessage`
    /// (`ListPlayersCommand.cs:12-16`): `/playing` replies only to the
    /// caller (`SendChatMessageToClient`) with
    /// `string.Join(", ", Main.player where player.active select player.name)`
    /// in `ChatColors.ServerMessage`. The host relay supplies the live roster
    /// through `command_roster`; the single-player/sender fallback is
    /// unchanged.
    #[test]
    fn playing_lists_the_active_roster_joined_by_comma() {
        let mut chat = ChatMonitor::default();
        chat.command_roster = vec![("Host".into(), 2, 0), ("Client".into(), 0, 1)];
        chat.send_with(
            "/players",
            "Client",
            &mut tr_core::UnifiedRandom::new(7),
            &mut crate::emotes::EmoteSystem::default(),
            None,
        );
        assert_eq!(chat.messages[0].text, "Host, Client");
        assert_eq!(chat.messages[0].color, COLOR_SERVER_MESSAGE);
        assert!(!chat.messages[0].broadcast, "targeted at the caller");
    }

    /// c0538 — `AllDeathCommand.ProcessIncomingMessage` (`:12-25`) /
    /// `AllPVPDeathCommand.ProcessIncomingMessage` (`:12-25`): every active
    /// player in the roster, ordered by the death counter descending (LINQ
    /// `OrderByDescending` is stable, so ties keep `Main.player` slot order),
    /// one `BroadcastChatMessage` line per player in `ChatColors.Death`;
    /// the singular key at exactly 1.
    #[test]
    fn all_death_and_all_pvp_death_broadcast_every_roster_player_sorted() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut chat = ChatMonitor::default();
        // `Main.player` slot order: Host, Peer, Tie, Rookie (Host/Tie tie at 4).
        chat.command_roster = vec![
            ("Host".into(), 4, 1),
            ("Peer".into(), 5, 2),
            ("Tie".into(), 4, 0),
            ("Rookie".into(), 1, 0),
        ];
        let mut emotes = crate::emotes::EmoteSystem::default();
        let mut rng = tr_core::UnifiedRandom::new(7);
        chat.execute_command_with_deaths(
            "AllDeath",
            "",
            "Host",
            &mut rng,
            &mut emotes,
            None,
            None,
        );
        // The monitor is newest-first; the C# broadcasts in sorted order.
        let lines: Vec<&str> = chat.messages.iter().rev().map(|l| l.text.as_str()).collect();
        assert_eq!(
            lines,
            [
                "*Peer was slain 5 times.",
                "*Host was slain 4 times.",
                "*Tie was slain 4 times.",
                "*Rookie was slain 1 time.",
            ]
        );
        assert!(chat
            .messages
            .iter()
            .all(|l| l.color == COLOR_DEATH && l.broadcast));
        // `AllPVPDeath` reads the PVP counter instead (Host 1 -> singular 26;
        // Tie/Rookie 0 keep the slot order and the plural 24).
        chat.messages.clear();
        chat.execute_command_with_deaths(
            "AllPVPDeath",
            "",
            "Host",
            &mut rng,
            &mut emotes,
            None,
            None,
        );
        let lines: Vec<&str> = chat.messages.iter().rev().map(|l| l.text.as_str()).collect();
        assert_eq!(
            lines,
            [
                "*Peer was slain by other players 2 times.",
                "*Host was slain by other players 1 time.",
                "*Tie was slain by other players 0 times.",
                "*Rookie was slain by other players 0 times.",
            ]
        );
    }

    /// A08-0059 — `Item.SetDefaults`'s epilogue (`Item.cs:41112-41115`)
    /// turns a deprecated id to air (`TurnToAir`), so `ItemTagHandler.Parse`
    /// returns the plain `TextSnippet(text)` (`ItemTagHandler.cs:61-64`):
    /// `[i:6171]` stays the literal text "6171" in White, not a 24 px
    /// `[None]` item snippet.
    #[test]
    fn a08_0059_deprecated_item_tag_is_plain_text() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        assert!(item_from_tag("[i:6171]").is_none(), "Bejeweled Staff is air");
        assert!(item_from_tag("[i:2773]").is_none(), "Vortex Chainsaw is air");
        assert_eq!(item_from_tag("[i:2]").map(|i| i.kind), Some(2));
        let spans = parse_message("[i:6171]", [255, 255, 255]);
        assert_eq!(spans.len(), 1);
        assert_eq!(spans[0].kind, ChatSnippetKind::Text);
        assert_eq!(spans[0].text, "6171");
        assert_eq!(spans[0].color, [255, 255, 255]);
        assert!(!spans[0].delete_whole, "Backspace trims one character");
        assert_eq!(spans[0].text_original, "[i:6171]");
        // The full tag range clamps past `ItemID.Count` to air too.
        assert!(item_from_tag("[i:40000]").is_none());
    }

    /// A08-0060 — `ChatMessageContainer` treats only `-1` as the live
    /// `Main.ChatLineWidthLimit` (`ChatMessageContainer.cs:39-42`, `:65-69`).
    /// Any other negative `_widthLimitInPixels` goes straight to
    /// `WordwrapStringSmart`, whose `maxWidth >= 0f` / `<= 0` gates
    /// (`ChatManager.cs:142`, `DynamicSpriteFont.CreateWrappedText`) leave it
    /// unwrapped and never re-wrap it when the live limit changes.
    #[test]
    fn a08_0060_only_minus_one_width_limit_follows_the_live_limit() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut chat = ChatMonitor::default();
        chat.open = true;
        chat.prepare_wrap(None, 80);
        // -1: follows the live limit and re-wraps when it changes.
        chat.new_text("aaaa bbbb cccc", COLOR_DEATH);
        assert_eq!(chat.messages[0].line_count(), 2);
        chat.prepare_wrap(None, 400);
        assert_eq!(chat.messages[0].line_count(), 1);
        // -2: a fixed negative limit — one unwrapped row, never re-wrapped.
        chat.new_text_with_limit("aaaa bbbb cccc", COLOR_DEATH, -2);
        assert_eq!(chat.messages[0].wrap_width, -2);
        assert_eq!(chat.messages[0].line_count(), 1);
        assert_eq!(
            chat.visible_lines(true).next().unwrap().text,
            "aaaa bbbb cccc"
        );
        chat.prepare_wrap(None, 8);
        assert_eq!(chat.messages[0].wrap_width, -2);
        assert_eq!(chat.messages[0].line_count(), 1, "negative limit is not re-wrapped");
    }

    /// A08-0062 — `ChatHelper.DisplayMessage` prefixes the author through
    /// `NameTagHandler.GenerateTag` (`ChatHelper.cs:88`,
    /// `NameTagHandler.cs:13-16`): brackets in a party author's name stay
    /// literal text, not live chat markup.
    #[test]
    fn a08_0062_party_chat_escapes_name_tag_brackets() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut p = crate::player::Player::spawn(&tr_core::World::new("t".into(), 64, 800));
        p.team = 2;
        let mut chat = ChatMonitor::default();
        chat.net_mode = 2;
        chat.send_with(
            "/p hi",
            "[c/FF0000:x]",
            &mut tr_core::UnifiedRandom::new(7),
            &mut crate::emotes::EmoteSystem::default(),
            Some(&p),
        );
        assert_eq!(chat.messages[0].text, "<[c/FF0000:x]> hi");
        let spans = &chat.messages[0].spans;
        assert_eq!(spans[0].kind, ChatSnippetKind::Text);
        assert_eq!(spans[0].text, "<[c/FF0000:x]>");
        assert!(
            spans.iter().all(|s| s.kind == ChatSnippetKind::Text && s.color != [255, 0, 0]),
            "the bracket name is no live color tag"
        );
        assert_eq!(chat.messages[0].color, team_color(2));
        assert_eq!(chat.messages[0].original, "hi");
    }

    /// A08-0224 — `Utils.ParseCommandPrefix` (`Utils.cs:2986`):
    /// `StartsWith(prefix, ignoreCase: true, CultureInfo.InvariantCulture)`
    /// folds `ß`/`ẞ` to `ss` (NLS invariant ignore-case: `/ßp` ≡ `/ssp`,
    /// `/boßschaden` ≡ `/bossschaden`) and the Kelvin sign U+212A to `k`.
    #[test]
    fn a08_0224_command_prefix_invariant_case_fold() {
        assert_eq!(
            parse_command_prefix("/ßp hi", "/ssp"),
            Some("hi".to_string())
        );
        assert_eq!(parse_command_prefix("/ßp", "/ssp"), Some(String::new()));
        assert_eq!(parse_command_prefix("/ssp", "/ssp"), Some(String::new()));
        assert_eq!(
            parse_command_prefix("/boßschaden x", "/bossschaden"),
            Some("x".to_string())
        );
        assert_eq!(
            parse_command_prefix("/SSP x", "/ssp"),
            Some("x".to_string())
        );
        assert_eq!(
            parse_command_prefix("/\u{212A}pn", "/kpn"),
            Some(String::new())
        );
        // Non-matches stay rejected (the space/end rule is untouched).
        assert_eq!(parse_command_prefix("/ßpx", "/ssp"), None);
        assert_eq!(parse_command_prefix("/sspx", "/ssp"), None);
        assert_eq!(parse_command_prefix("/p hi", "/ssp"), None);
    }

    /// A08-0225 — `int.TryParse` (`NumberStyles.Integer`, `ItemTagHandler.cs:57`)
    /// accepts only the ASCII whitespace set (space, TAB, LF, VT, FF, CR)
    /// around the number; Unicode-only spaces (NBSP, U+2003, U+3000) keep the
    /// item/glyph tag literal text.
    #[test]
    fn a08_0225_try_parse_int_ascii_whitespace_only() {
        assert_eq!(try_parse_int(" 5\t"), Some(5));
        assert_eq!(try_parse_int("\x0b-7\r\n"), Some(-7));
        assert_eq!(try_parse_int(" +12 "), Some(12));
        assert_eq!(try_parse_int("\u{a0}5"), None);
        assert_eq!(try_parse_int("\u{2003}5"), None);
        assert_eq!(try_parse_int("5\u{3000}"), None);
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        assert_eq!(
            parse_message("[i:\u{a0}2]", [255, 255, 255])[0].kind,
            ChatSnippetKind::Text
        );
        assert_eq!(
            parse_message("[i: 2]", [255, 255, 255])[0].kind,
            ChatSnippetKind::Item
        );
        let glyph = parse_message("[g:\u{2003}5]", [255, 255, 255]);
        assert_eq!(glyph[0].kind, ChatSnippetKind::Text);
        assert_eq!(
            parse_message("[g: 5]", [255, 255, 255])[0].kind,
            ChatSnippetKind::Glyph { index: 5, style: None }
        );
        // `[i/s<U+00A0>5:2]` keeps stack 1 instead of parsing 5.
        assert_eq!(
            parse_message("[i/s\u{a0}5:2]", [255, 255, 255])[0].text,
            "[Dirt Block]"
        );
    }

    /// A08-0227 — `ItemTagHandler.Parse` (`ItemTagHandler.cs:88-91`) runs
    /// `item.Prefix((byte)…)` on ONE item instance, so repeated `p` options
    /// compound the stat multipliers / rarity shift (`Item.cs:571-611`) and
    /// the reroll gate reads the LIVE stats (`Item.cs:1058-1074`).
    #[test]
    fn a08_0227_repeated_prefix_option_compounds_stats() {
        use crate::prefix::PrefixRandom;
        struct SeqRng {
            next: std::collections::VecDeque<i32>,
            draws: usize,
        }
        impl PrefixRandom for SeqRng {
            fn next_max(&mut self, max: i32) -> i32 {
                self.draws += 1;
                let v = self.next.pop_front().unwrap_or(0);
                assert!(v < max, "scripted draw {v} >= max {max}");
                v
            }
        }
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        // Wooden Sword (24): base damage 7, rare 0. p5 (dmg ×1.15, value ×1.15
        // -> rare +1) twice: 7 -> 8 -> 9, rare 0 -> 1 -> 2 (green).
        let (slot, stats) = parse_item_slot_with("24", "p5,p5", None).unwrap();
        assert_eq!((slot.kind, slot.prefix), (24, 5));
        assert_eq!(stats.damage, 9);
        assert_eq!(stats.rare, 2);
        let doubled = parse_message("[i/p5,p5:24]", [255, 255, 255]);
        assert_eq!(doubled[0].color, COLOR_RARITY_GREEN);
        let single = parse_message("[i/p5:24]", [255, 255, 255]);
        assert_eq!(single[0].color, COLOR_RARITY_BLUE);
        // `Prefix(0)` returns false without touching the earlier prefix.
        let (_, zero) = parse_item_slot_with("24", "p5,p0", None).unwrap();
        assert_eq!((zero.damage, zero.rare), (8, 1));
        // Live-stats rejection: Wooden Sword useAnimation 20 under ten p15
        // (spd ×0.85) walks 20→17→14→12→10→8→7→6→5→4→3; the eleventh p15
        // rounds 3×0.85=2.55 back to 3 -> rejected, Next(4)=0 ends at prefix 0
        // (`Item.cs:538-541`), 1 draw. The base-stats gate would accept
        // (20×0.85=17 != 20) and take no draw, keeping prefix 15.
        let mut rng = SeqRng {
            next: [0].into_iter().collect(),
            draws: 0,
        };
        let options = "p15,p15,p15,p15,p15,p15,p15,p15,p15,p15,p15";
        let slot = item_from_tag_rng(&format!("[i/{options}:24]"), &mut rng).unwrap();
        assert_eq!(rng.draws, 1);
        assert_eq!(slot.prefix, 0);
        // Without the RNG the rejected eleventh p15 leaves the accumulated
        // ten-step stats chain intact and keeps the earlier prefix.
        let (slot, stats) =
            parse_item_slot_with("24", "p15,p15,p15,p15,p15,p15,p15,p15,p15,p15,p15", None)
                .unwrap();
        assert_eq!(slot.prefix, 15);
        assert_eq!(stats.use_animation, 3);
    }

    /// A08-0229 — `ItemSnippet.OnHover`/`UniqueDraw` read the single `_item`
    /// built in `Parse` (`ItemTagHandler.cs:13,29-33,46`), whose `[i/pN:…]`
    /// `Item.Prefix` roll uses `Main.rand`. The span keeps that parsed slot,
    /// so hover/icon see the rolled prefix instead of the RNG-less re-parse's
    /// 0 for a rejected prefix.
    #[test]
    fn a08_0229_item_span_keeps_rolled_prefix_for_hover() {
        use crate::prefix::PrefixRandom;
        struct SeqRng(std::collections::VecDeque<i32>);
        impl PrefixRandom for SeqRng {
            fn next_max(&mut self, max: i32) -> i32 {
                let v = self.0.pop_front().unwrap_or(0);
                assert!(v < max, "scripted draw {v} >= max {max}");
                v
            }
        }
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        // Iron Broadsword (4), p26 rejected on 0 mana -> Next(4)=1 reroll,
        // Next(40)=5 -> prefix 6 (same script as the reroll test above).
        let mut rng = SeqRng([1, 5].into_iter().collect());
        let spans = parse_message_rng("[i/p26:4]", [255, 255, 255], &mut rng);
        assert_eq!(spans[0].kind, ChatSnippetKind::Item);
        assert_eq!(
            spans[0].item.map(|i| (i.kind, i.prefix, i.count)),
            Some((4, 6, 1))
        );
        // The RNG-less re-parse (old hover/icon path) cannot reproduce it.
        assert_eq!(item_from_tag(&spans[0].text_original).unwrap().prefix, 0);
    }

    /// A08-0230 — `NetworkText.ToString()` catches `FormatException` from
    /// `string.Format` for `Mode.LocalizationKey` and returns `""`
    /// (`NetworkText.cs:146-176`); an absent key returns the key verbatim
    /// without formatting (`LanguageManager.cs:494-501`).
    #[test]
    fn a08_0230_wire_text_key_malformed_format_resolves_empty() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::test_register_source(
            "Terraria.Localization.Content.en-US.Chat.json",
            r#"{
                "Chat": { "Good": "hello {0}", "Broken": "hello {1}" },
                "Crossplay": { "UPNPMessage": "IP {1}" }
            }"#,
        );
        assert_eq!(
            WireText::key("Chat.Good", vec![WireText::literal("world")]).resolve(),
            "hello world"
        );
        assert_eq!(
            WireText::key("Chat.Broken", vec![WireText::literal("world")]).resolve(),
            "",
            "malformed placeholder -> SetToEmptyLiteral()"
        );
        assert_eq!(
            WireText::key("Chat.Missing{1}", Vec::new()).resolve(),
            "Chat.Missing{1}",
            "absent key is returned verbatim"
        );
        // The masked Crossplay.UPNPMessage path (`net.rs`) resolves through
        // the same Catch arm.
        let masked = crate::net::NetText::from_key(
            "Crossplay.UPNPMessage",
            vec![WireText::literal("secret12")],
        );
        assert_eq!(masked.resolve_with(true), "");
    }

    /// A08-0231 — `NetworkText.SerializeSubstitutionList`
    /// (`NetworkText.cs:72-82`) writes the count byte `(byte)Length` and
    /// serializes only `Length & 0xFF` substitutions.
    #[test]
    fn a08_0231_wire_text_serializes_only_counted_substitutions() {
        use crate::net::NetWriter;
        let subs = |n: usize| vec![WireText::literal("x"); n];
        let len = |w: WireText| w.write_to(NetWriter::open(0)).finish().len();
        let key0 = len(WireText::key("k", Vec::new()));
        let fmt0 = len(WireText::formattable("t", Vec::new()));
        // 256 -> count byte 0: no substitution bytes follow.
        assert_eq!(len(WireText::key("k", subs(256))), key0);
        assert_eq!(len(WireText::formattable("t", subs(256))), fmt0);
        // 257 -> count byte 1: exactly one literal (mode + len + char = 3).
        assert_eq!(len(WireText::key("k", subs(257))), key0 + 3);
        assert_eq!(len(WireText::formattable("t", subs(257))), fmt0 + 3);
    }

    /// A08-0234 — `ChatMessageContainer.OnWidthLimitChanged` + `Refresh`
    /// (`ChatMessageContainer.cs:37-43,60-77`): on a `Main.ChatLineWidthLimit`
    /// change a live-width (`-1`) container re-runs `WordwrapStringSmart` →
    /// `ParseMessage` (`Utils.cs:859`), so a rejected `[i/pN:…]` prefix reroll
    /// draws on the live `Main.rand` again and a rarity-0 item re-reads the
    /// live `Main.mouseTextColor`; fixed-width containers never invalidate and
    /// the Say line re-parses its displayed `[n:…]` text, not the bare relay
    /// form.
    #[test]
    fn a08_0234_width_limit_change_reparses_live_lines_on_live_rng() {
        use crate::prefix::PrefixRandom;
        struct SeqRng {
            next: std::collections::VecDeque<i32>,
            draws: usize,
        }
        impl PrefixRandom for SeqRng {
            fn next_max(&mut self, max: i32) -> i32 {
                self.draws += 1;
                let v = self.next.pop_front().unwrap_or(0);
                assert!(v < max, "scripted draw {v} >= max {max}");
                v
            }
        }
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        // Append parse: Iron Broadsword (4), p26 rejected on 0 mana ->
        // Next(4)=1, Next(40)=5 -> PREFIXES_FOR_SWORDS[5] = 6; then [2] = 3
        // and [3] = 4 for the two width-change re-parses.
        let mut rng = SeqRng {
            next: [1, 5, 1, 2, 1, 3].into_iter().collect(),
            draws: 0,
        };
        let mut chat = ChatMonitor::default();
        chat.wave_color = 200;
        // Fixed-width container (`_widthLimitInPixels != -1`): never invalidated.
        chat.new_text_with_limit("[i:2]", [255, 255, 255], 460);
        // Live-width rarity-0 item: the append parse reads wave_color (200).
        chat.new_text_rng("[i:2]", [255, 255, 255], &mut rng);
        // Live-width Say line: displayed text has `[n:Belsin]`, relay form is bare.
        chat.new_text_wire_rng(
            "[n:Belsin] [i/p26:4]",
            "[i/p26:4]",
            [255, 255, 255],
            &mut rng,
        );
        assert_eq!(rng.draws, 2);
        assert_eq!(chat.messages[0].original, "[i/p26:4]");
        assert_eq!(chat.messages[0].spans[2].item.unwrap().prefix, 6);
        assert_eq!(
            chat.messages[0].text,
            format!("<Belsin> [{}]", crate::lang::prefixed_item_name(4, 6))
        );
        assert_eq!(chat.messages[1].spans[0].color, [200, 200, 200]);

        // First update-side read only latches Main.ChatLineWidthLimit.
        chat.refresh_width_limit(400, 180, None, &mut rng);
        assert_eq!(rng.draws, 2);
        assert_eq!(chat.messages[0].spans[2].item.unwrap().prefix, 6);

        // Limit change: the `-1` lines re-parse on the live stream (prefix 3,
        // live mouseTextColor 100); the fixed-width line is untouched.
        chat.refresh_width_limit(500, 100, None, &mut rng);
        assert_eq!(rng.draws, 4);
        assert_eq!(chat.messages[0].spans[2].item.unwrap().prefix, 3);
        assert_eq!(
            chat.messages[0].text,
            format!("<Belsin> [{}]", crate::lang::prefixed_item_name(4, 3)),
            "re-parses the displayed text, not the bare relay form"
        );
        assert_eq!(chat.messages[0].wrap_width, 500);
        assert_eq!(chat.messages[1].spans[0].color, [100, 100, 100]);
        assert_eq!(chat.messages[2].spans[0].color, [200, 200, 200]);
        assert_eq!(chat.messages[2].wrap_width, 460);
        assert_eq!(chat.messages[2].lines.len(), 1);

        // Same limit again: no re-parse, no RNG draw.
        chat.refresh_width_limit(500, 100, None, &mut rng);
        assert_eq!(rng.draws, 4);
        assert_eq!(chat.messages[0].spans[2].item.unwrap().prefix, 3);

        // Next change re-parses again (prefix 4); fixed-width still untouched.
        chat.refresh_width_limit(600, 100, None, &mut rng);
        assert_eq!(rng.draws, 6);
        assert_eq!(chat.messages[0].spans[2].item.unwrap().prefix, 4);
        assert_eq!(chat.messages[0].wrap_width, 600);
        assert_eq!(chat.messages[2].spans[0].color, [200, 200, 200]);
        assert_eq!(chat.messages[2].lines.len(), 1);
    }

    /// A05 C0731 — `RemadeChatMonitor.DrawChat` reads the cached
    /// `GetSnippetWithInversedIndex` rows instead of cloning them per frame:
    /// `visible_lines` must yield borrows of the container's cached rows, and
    /// re-wrapping must refresh that cache in place.
    #[test]
    fn a5_c0731_visible_lines_borrows_cached_rows() {
        let mut chat = ChatMonitor::default();
        chat.open = true;
        chat.new_text("aaaa bbbb cccc", COLOR_DEATH);
        chat.prepare_wrap(None, 80);
        assert_eq!(chat.messages[0].line_count(), 2);
        assert_eq!(chat.messages[0].rows.len(), 2);
        let row = chat.visible_lines(true).next().unwrap();
        assert!(
            std::ptr::eq(row, &chat.messages[0].rows[0]),
            "the row is borrowed from the cached container rows (no per-frame clone)"
        );
        assert_eq!(row.text, "cccc");
        assert_eq!(row.color, COLOR_DEATH);
        // Re-wrap refreshes the cached rows.
        chat.prepare_wrap(None, 400);
        assert_eq!(chat.messages[0].line_count(), 1);
        assert_eq!(chat.messages[0].rows.len(), 1);
        let rows: Vec<_> = chat.visible_lines(true).collect();
        assert_eq!(rows.len(), 1);
        assert!(std::ptr::eq(rows[0], &chat.messages[0].rows[0]));
        assert_eq!(rows[0].text, "aaaa bbbb cccc");
    }

    /// A05 C0732 — `RockPaperScissorsCommand.ProcessOutgoingMessage`
    /// (`:14`) and `EmojiCommand.ProcessOutgoingMessage` (`:48`) gate on
    /// `Main.netMode != 2 && Main.LocalPlayer.dead`: a listen host
    /// (`net_mode == 2`) may run `/rps` and `/emoji` while dead; single-player
    /// and clients still silence the dead player.
    #[test]
    fn a5_c0732_rps_emoji_dead_gate_exempts_host() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut dead = crate::player::Player::spawn(&tr_core::World::new("t".into(), 64, 800));
        dead.dead = true;
        let mut rng = tr_core::UnifiedRandom::new(7);
        let mut emotes = crate::emotes::EmoteSystem::default();
        let mut sp = ChatMonitor::default();
        sp.execute_command_with_deaths("RPS", "", "Belsin", &mut rng, &mut emotes, Some(&dead), None);
        assert_eq!(sp.pending_npc_emote_react, None, "SP dead player silenced");
        sp.execute_command_with_deaths("Emoji", "heart", "Belsin", &mut rng, &mut emotes, Some(&dead), None);
        assert_eq!(sp.pending_npc_emote_react, None, "SP dead player silenced");
        let mut host = ChatMonitor::default();
        host.net_mode = 2;
        host.execute_command_with_deaths("RPS", "", "Belsin", &mut rng, &mut emotes, Some(&dead), None);
        let pick = host
            .pending_npc_emote_react
            .expect("a dead listen host can /rps (`Main.netMode != 2`)");
        assert!([36, 37, 38].contains(&pick));
        host.execute_command_with_deaths("Emoji", "heart", "Belsin", &mut rng, &mut emotes, Some(&dead), None);
        assert_eq!(host.pending_npc_emote_react, Some(0), "a dead listen host can /emoji");
    }
}
