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

/// `Player.KillMe`'s broadcast literal (`Player.cs:38920`):
/// `new Color(225, 25, 25)` — **not** `ChatColors.Death` (255, 25, 25,
/// which the `/death` commands use, K8-8).
pub const COLOR_DEATH_BROADCAST: [u8; 3] = [225, 25, 25];

/// `Main.mcColor` (`Main.cs:66765`): `new Color(1f, 0.6f, 0f)` → the
/// truncating `(int)(c * 255)` ctor → (255, 153, 0). Mediumcore chat colour
/// (`Player.ChatColor()`, `Player.cs:34745-34752`, K8-7).
pub const COLOR_MEDIUMCORE: [u8; 3] = [255, 153, 0];
/// `Main.hcColor` (`Main.cs:66766`): `new Color(1f, 0.15f, 0.1f)` →
/// (255, 38, 25). Hardcore chat colour (K8-7).
pub const COLOR_HARDCORE: [u8; 3] = [255, 38, 25];

/// `Player.ChatColor()` (`Player.cs:34745-34752`): difficulty 1 → `mcColor`,
/// 2 → `hcColor`, everything else (classic/Journey) → `Color.White`.
pub fn chat_color(difficulty: u8) -> [u8; 3] {
    match difficulty {
        1 => COLOR_MEDIUMCORE,
        2 => COLOR_HARDCORE,
        _ => [255, 255, 255],
    }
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

/// `Main.ChatLineWidthLimit` (`Main.cs:2825`):
/// `(int)(screenWidth * (1f / UIScale)) - 320`. The whole log re-wraps when
/// this changes (`RemadeChatMonitor.Update` `:117-124`).
pub fn chat_line_width_limit(screen_width: f32, ui_scale: f32) -> i32 {
    (screen_width / ui_scale) as i32 - 320
}

/// `AchievementTagHandler`'s snippet text (`AchievementTagHandler.cs:18-34`):
/// the stored line carries `[a:NAME]` (`GenerateTag`, `:37-40`) and the draw
/// parses it into a snippet whose text is `achievement.FriendlyName.Value`
/// (`Achievements/FOUND_GRAVEYARD_Name`), LightBlue. The port's lines are flat
/// strings, so the tag is resolved to the localized friendly name at append —
/// the same visible result without the clickable snippet.
fn resolve_achievement_tags(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("[a:") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 3..];
        let Some(end) = after.find(']') else {
            out.push_str(&rest[start..]);
            return out;
        };
        let name = &after[..end];
        let key = crate::ui::achievements::name_key(name);
        let friendly = crate::lang::text(&key);
        // `ITagHandler.Parse`'s null arm (`AchievementTagHandler.cs:30-33`):
        // an unknown achievement keeps the raw text.
        out.push_str(if friendly == key { name } else { &friendly });
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

/// One `ChatMessageContainer` — the parsed text, its flat color (the
/// port's lines carry no `[c:...]` snippet markup yet) and the wrapped rows
/// (`Utils.WordwrapStringSmart(..., Main.ChatLineWidthLimit, 10)`).
#[derive(Clone, Debug, PartialEq)]
pub struct ChatLine {
    pub text: String,
    pub color: [u8; 3],
    /// `ChatMessageContainer._timeLeft` (`ChatMessageContainer.cs:19`):
    /// the corner-visibility countdown, armed to [`MESSAGE_SHOW_TIME`] on
    /// insertion and decremented once per game update by
    /// [`ChatMonitor::update`].
    pub time_left: u32,
    /// `ChatMessageContainer._parsedText` (`ChatMessageContainer.cs:13`):
    /// the wrapped rows the draw walks (`:83`). Empty until
    /// [`ChatMonitor::prepare_wrap`] runs — the C# `_prepared` latch keeps
    /// `Refresh` lazy (`:62-77`), so an unprepared container draws its one
    /// flat row in the port.
    lines: Vec<String>,
    /// `ChatMessageContainer._widthLimitInPixels` (`:17`): the width the
    /// rows were wrapped at; `i32::MIN` = still unprepared.
    wrap_width: i32,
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
}

/// One drawn line of [`ChatMonitor::visible_lines`] — `RemadeChatMonitor.DrawChat`'s
/// `GetSnippetWithInversedIndex` arm (`RemadeChatMonitor.cs:76-97`).
#[derive(Clone, Debug, PartialEq)]
pub struct ChatRow {
    pub text: String,
    pub color: [u8; 3],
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
    /// `Main.textBlinkerCount` — frames since the cursor last toggled
    /// (advanced by the chat draw, `Main.cs:40928-40944`).
    pub blink_timer: u32,
    /// `Main.textBlinkerState`: `1` draws the `|` cursor.
    pub blink_on: bool,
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
    /// W4-g23 — `Main.NewText`/`NewTextMultiline`'s `PlaySound(12)` tails
    /// (`Main.cs:64635`/`:64641`): one legacy id per append, drained by the
    /// App once per frame (`ChatMonitor` has no `Audio` — the pure monitor
    /// records the cue, the frame loop plays it). The C# plays inline at
    /// the append; the port's drain preserves the per-line count and order.
    pending_cues: Vec<u32>,
}

impl ChatMonitor {
    /// `RemadeChatMonitor.AddNewMessage` (`:40-52`): insert at the head,
    /// trim past the 500-line cap. The container's `SetContents`
    /// (`ChatMessageContainer.cs:27-35`) arms the 600-tick visibility
    /// timer — the new line belongs to the always-visible corner set
    /// immediately.
    pub fn new_text(&mut self, text: impl Into<String>, color: [u8; 3]) {
        let text = resolve_achievement_tags(&text.into());
        self.messages.insert(
            0,
            ChatLine {
                text,
                color,
                time_left: MESSAGE_SHOW_TIME,
                lines: Vec::new(),
                wrap_width: i32::MIN,
            },
        );
        while self.messages.len() > MESSAGE_CAP {
            self.messages.pop();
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

    /// W4-g23 — the App-side drain of [`Self::take_pending_cues`]: plays each
    /// queued `NewText` tail through `Audio` (12 → `Menu_Tick`, the
    /// `Main.cs:64635`/`:64641` ids). The frame loop calls this once per
    /// frame; the achievement subscriber calls it inline after its append.
    pub fn drain_new_text_cues(&mut self, audio: &crate::audio::Audio) {
        for id in self.take_pending_cues() {
            audio.play(match id {
                10 => "Menu_Open",
                11 => "Menu_Close",
                _ => "Menu_Tick", // 12
            });
        }
    }

    /// `ChatMessageContainer.Refresh` (`ChatMessageContainer.cs:60-77`) over
    /// the whole log: wraps every container whose `_widthLimitInPixels`
    /// differs from the live `Main.ChatLineWidthLimit` into at most
    /// [`MAX_CHAT_LINES`] rows via `Utils.WordwrapStringSmart(..., limit, 10)`
    /// (`:70`). The port's lines are flat text (no `[c:...]` markup yet), so
    /// `CreateWrappedText` is the faithful flat analogue. `RemadeChatMonitor.Update`
    /// invalidates on a limit change (`:117-124`); the per-container
    /// `wrap_width` comparison folds that in. `font = None` is the bitmap
    /// fallback (`text_wrap`'s 8 px/char stand-in).
    pub fn prepare_wrap(
        &mut self,
        font: Option<&crate::assets::UiFont>,
        width_limit: i32,
    ) {
        let culture = crate::lang::active_culture();
        for line in &mut self.messages {
            if line.wrap_width != width_limit {
                line.lines = crate::ui::text_wrap::wordwrap_string(
                    font,
                    &line.text,
                    width_limit as f32,
                    MAX_CHAT_LINES,
                    culture,
                );
                line.wrap_width = width_limit;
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
        let max = (width_limit - 10) as f32;
        loop {
            let x = measure(&self.text);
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
    }

    /// `RemadeChatMonitor.Update` (`:115-129`) → each container's
    /// `ChatMessageContainer.Update` (`ChatMessageContainer.cs:45-52`):
    /// one tick off every live `_timeLeft`, once per game update
    /// (`Main.cs:17282` — after the gated `DoUpdateInWorld`, so it runs
    /// on stepper-blocked frames but not while the game or focus pause
    /// holds). The width-limit re-parse lives in [`Self::prepare_wrap`]
    /// (the C# invalidates here and re-wraps on the next `Refresh`, `:117-124`).
    pub fn update(&mut self) {
        // `Main.DrawPlayerChat`'s blinker (`Main.cs:40932-40946`): the C#
        // advances it once per DRAWN frame while the input is open. The port
        // draws at the monitor's rate (often > 60 Hz), so the counter rides
        // the fixed 60 Hz update instead — the vanilla XNA draw rate.
        if self.open {
            self.blink_timer = self.blink_timer.wrapping_add(1);
            if self.blink_timer >= 20 {
                self.blink_timer = 0;
                self.blink_on = !self.blink_on;
            }
        }
        for line in &mut self.messages {
            if line.time_left > 0 {
                line.time_left -= 1;
            }
        }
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
            self.start_line = self.start_line.saturating_sub((-lines_offset) as usize);
        }
        self.start_line = self.start_line.min(self.total_lines().saturating_sub(SHOW_COUNT));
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
    pub fn visible_lines(&self, drawing_player_chat: bool) -> impl Iterator<Item = ChatRow> {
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
        let mut rows = Vec::new();
        let mut shown = 0usize;
        while shown < SHOW_COUNT && container < self.messages.len() {
            let message = &self.messages[container];
            if !(drawing_player_chat || message.can_be_shown_when_chat_is_closed()) {
                break;
            }
            let count = message.line_count();
            while row_in_container < count && shown < SHOW_COUNT {
                rows.push(ChatRow {
                    text: message.line_text(row_in_container).to_string(),
                    color: message.color,
                });
                row_in_container += 1;
                shown += 1;
            }
            if row_in_container >= count {
                container += 1;
                row_in_container = 0;
            }
        }
        rows.into_iter()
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
        // `DoUpdate_HandleChat` (`Main.cs:18355`): the command processor runs
        // only for a non-empty `Main.chatText`; an empty Enter just closes.
        if raw.is_empty() {
            return;
        }
        // `Player.ChatColor()` (`Player.cs:34745-34752`) — the Say line and
        // the overhead both ride the local player's difficulty colour
        // (K8-7). Without a player (`send`, the headless path) classic
        // White stands in.
        let say_color = chat_color(player.map_or(0, |p| p.difficulty));
        let Some(command) = raw.strip_prefix('/') else {
            self.say(raw, player_name, say_color);
            return;
        };
        // `Utils.ParseCommandPrefix` (`Utils.cs:2820-2837`): the prefix must
        // be followed by end-of-string or exactly one space; the remainder is
        // everything after that single space (extra spaces stay). Matching is
        // case-insensitive (`LocalizedText.ParseCommandPrefix`, `:186-193`).
        let (name, rest) = match command.split_once(' ') {
            Some((n, r)) => (n, r),
            None => (command, ""),
        };
        // `ChatCommandProcessor.AddCommand` registers every
        // `ChatCommand.<Name>` localization key (and its `_`-suffixed
        // aliases, `:20-41`) as the prefix. en-US values
        // (`Content.en-US.Game.json:205-220`): Party `/p`, Emote `/me`,
        // Playing_0 `/playing`, Playing_1 `/players`, Roll `/roll`,
        // Emoji_0 `/emoji`, Emoji_1 `/e`, plus the exact-command keys.
        // There is no `Say` prefix — Say is the *default* command, so
        // `/say`, `/party` and `/emote` do **not** match (K8-9).
        match name.to_ascii_lowercase().as_str() {
            "p" => {
                // `PartyChatCommand` (`:11-20`): no team -> the no-team
                // error; the port is single-player (team 0), so the error
                // arm always applies.
                self.new_text(crate::lang::text("LegacyMultiplayer.10"), COLOR_SERVER_MESSAGE);
            }
            "roll" => {
                // `RollCommand.ProcessIncomingMessage` (`:14-18`):
                // `*{name} rolls a {1..100}` in the ServerMessage color —
                // `Lang.mp[9]` = "rolls a" (`Legacy.json:839`).
                // `Main.rand.Next(1, 101)` (`RollCommand.cs:14`) — the bare
                // `Main.rand` stream the caller feeds (`global`).
                let num = rng.next_range(1, 101);
                self.new_text(format!("*{player_name} rolls a {num}"), COLOR_SERVER_MESSAGE);
            }
            "rps" => {
                // `RockPaperScissorsCommand.ProcessOutgoingMessage` (`:10-30`):
                // dead players are silenced (`:12-16`), the pick is
                // `NextFromList(RPSRock, RPSPaper, RPSScissors)` (`:23`)
                // shown as the 360-tick emote bubble.
                if player.is_some_and(|p| p.dead) {
                    return;
                }
                // `Main.rand.NextFromList<int>(37, 38, 36)` (`RockPaperScissorsCommand.cs:23`).
                let pick = rng.next_from_slice(&[37i32, 38, 36]);
                emotes.new_bubble(pick);
            }
            "me" => {
                // `EmoteCommand.ProcessIncomingMessage` (`EmoteCommand.cs:12-19`):
                // only a non-empty remainder broadcasts; the empty `/me`
                // appends nothing (K8-10). The third-person line uses the
                // hardcoded (200,100,0).
                if !rest.is_empty() {
                    self.new_text(format!("*{player_name} {rest}"), [200, 100, 0]);
                }
            }
            "e" | "emoji" => {
                // `EmojiCommand.ProcessOutgoingMessage` (`:44-72`): the int
                // parse first, then the name table; a dead player is
                // silenced (`:46-49`), a bad argument just consumes.
                if player.is_some_and(|p| p.dead) {
                    return;
                }
                if let Some(id) = crate::emotes::resolve(rest.trim()) {
                    emotes.new_bubble(id);
                }
            }
            "help" => {
                // `HelpCommand.ComposeMessage` (`:39-64`): one `NetworkText`
                // with every `ChatCommandDescription.*` row joined by '\n',
                // in `Language.FindAll` insertion order — the
                // `Content.en-US.Game.json:221-233` order (K8-12). The
                // monitor's 10-row cap clips the tail, exactly like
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
                let text = keys
                    .iter()
                    .map(|k| crate::lang::text(*k))
                    .collect::<Vec<_>>()
                    .join("\n");
                self.new_text(text, COLOR_SERVER_MESSAGE);
            }
            "playing" | "players" => {
                // `ListPlayersCommand` (`:8-14`): the online roster joined
                // with ", " — the port is always the one local player.
                self.new_text(player_name, COLOR_SERVER_MESSAGE);
            }
            "death" => {
                // `DeathCommand` (`:11-18`): the singular/plural keys by the
                // counter, in the Death color.
                let count = player.map_or(0, |p| p.deaths_pve);
                let key = if count == 1 {
                    "LegacyMultiplayer.25"
                } else {
                    "LegacyMultiplayer.23"
                };
                self.new_text(
                    &crate::lang::text_args(key, &[player_name.to_string(), count.to_string()]),
                    COLOR_DEATH,
                );
            }
            "pvpdeath" => {
                // `PVPDeathCommand` (`:11-18`): the PVP counter, same keys.
                let count = player.map_or(0, |p| p.deaths_pvp);
                let key = if count == 1 {
                    "LegacyMultiplayer.26"
                } else {
                    "LegacyMultiplayer.24"
                };
                self.new_text(
                    &crate::lang::text_args(key, &[player_name.to_string(), count.to_string()]),
                    COLOR_DEATH,
                );
            }
            "alldeath" | "allpvpdeath" => {
                // `AllDeathCommand`/`AllPVPDeathCommand` (`:11-20`): the
                // active players ordered by the counter descending — the
                // port has the one local player.
                let pvp = name.eq_ignore_ascii_case("allpvpdeath");
                let count = player.map_or(0, |p| if pvp {
                    p.deaths_pvp
                } else {
                    p.deaths_pve
                });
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
                self.new_text(
                    &crate::lang::text_args(key, &[player_name.to_string(), count.to_string()]),
                    COLOR_DEATH,
                );
            }
            "bossdamage" => {
                // `BossDamageCommand.ProcessIncomingMessage` (`:11-25`)
                // iterates `NPCDamageTracker.RecentAttempts()`; with no
                // tracked attempt it prints **nothing** (never the help
                // description). The port has no `NPCDamageTracker` yet, so
                // this is the empty-attempt arm (K8-11).
            }
            _ => {
                // The unknown-command fallback: Say consumes the raw text
                // (`ChatCommandProcessor.cs:100-110`) — including the
                // leading slash/prefix, so `/say hi` shows `<n> /say hi`.
                self.say(raw, player_name, say_color);
            }
        }
    }
    /// `SayChatCommand.ProcessIncomingMessage` (`SayChatCommand.cs:9-18`) +
    /// `ChatHelper.DisplayMessage` (`ChatHelper.cs:81-98`): the message shows
    /// as `<name> {text}` in `Player.ChatColor()` (the caller passes the
    /// difficulty colour; classic is White). `ChatHelper.cs:88` prefixes
    /// `NameTagHandler.GenerateTag(name)` (`[n:Belsin]`), which
    /// `NameTagHandler.Parse` renders as `<Belsin>` (`NameTagHandler.cs:9-12`).
    fn say(&mut self, text: &str, player_name: &str, color: [u8; 3]) {
        self.new_text(format!("<{player_name}> {text}"), color);
        // `SayChatCommand.ProcessIncomingMessage` broadcasts AS the client
        // (`ChatHelper.cs:86-87`): the author's overhead arms with the
        // BARE text in the same `Player.ChatColor()`.
        self.pending_overhead = Some((text.to_string(), color));
    }
}

/// `Player.KillMe`'s death broadcast (`Player.cs:38920`): the literal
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
        // The author arm (`ChatHelper.cs:86-87`): the overhead intent
        // carries the BARE text, not the name-tag line.
        assert_eq!(
            chat.pending_overhead,
            Some(("hello world".to_string(), [255, 255, 255]))
        );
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
        assert!(chat.messages[0].text.starts_with("*Belsin rolls a "));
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

    #[test]
    fn the_death_broadcast_uses_the_killme_literal_color() {
        // `Player.KillMe` broadcasts `new Color(225, 25, 25)`
        // (`Player.cs:38920`) — not `ChatColors.Death` (255, 25, 25).
        let mut chat = ChatMonitor::default();
        broadcast_death(&mut chat, "Belsin was slain...");
        assert_eq!(chat.messages[0].text, "Belsin was slain...");
        assert_eq!(chat.messages[0].color, COLOR_DEATH_BROADCAST);
        assert_ne!(chat.messages[0].color, COLOR_DEATH);
    }

    /// `Player.ChatColor()` (`Player.cs:34745-34752`) + `Main.mcColor`/`hcColor`
    /// (`Main.cs:66765-66766`, XNA's truncating float→byte ctor): the Say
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
        // `/bossdamage` with no tracker prints nothing (never the help text).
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
        let rows: Vec<String> = chat.visible_lines(true).map(|r| r.text).collect();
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
    /// `Main.DoUpdate_HandleChat` (`Main.cs:18314-18334`): Up moves the window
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

    /// `Main.cs:40932-40946`: the blinker toggles every 20 frames while the
    /// input is open and only then; the fixed update drives it (the draw's
    /// rate is not the 60 Hz the C# counts).
    #[test]
    fn the_text_blinker_toggles_every_twenty_updates_while_open() {
        let mut chat = ChatMonitor::default();
        chat.open = true;
        for _ in 0..19 {
            chat.update();
        }
        assert!(!chat.blink_on, "19 ticks show no cursor");
        assert_eq!(chat.blink_timer, 19);
        chat.update();
        assert!(chat.blink_on, "the 20th tick toggles the cursor on");
        assert_eq!(chat.blink_timer, 0);
        for _ in 0..20 {
            chat.update();
        }
        assert!(!chat.blink_on, "the 40th tick toggles it back off");
        // Closed: the counter freezes (`drawingPlayerChat` gate).
        chat.open = true;
        chat.update();
        let frozen = chat.blink_timer;
        chat.open = false;
        for _ in 0..50 {
            chat.update();
        }
        assert_eq!(chat.blink_timer, frozen);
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

    /// `DoUpdate_HandleChat` (`Main.cs:18355`): an empty Enter never reaches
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

    /// W4-g23 — the `NewText` cue tail wiring (`Main.cs:64632-64642`): every
    /// append queues exactly one legacy 12 (`:64635`/`:64641`), the drain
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

    /// `Main.ChatLineWidthLimit` (`Main.cs:2825`):
    /// `(int)(screenWidth / UIScale) - 320`.
    #[test]
    fn the_chat_width_limit_divides_by_the_ui_scale() {
        assert_eq!(chat_line_width_limit(1600.0, 1.0), 1280);
        assert_eq!(chat_line_width_limit(1920.0, 1.5), 960);
    }

    /// `Main.cs:18338-18345`: the input trims its tail while the measured
    /// width exceeds `ChatLineWidthLimit - 10`, removing `1 + (int)(excess)/100`
    /// UTF-16 units per pass. K8-6.
    #[test]
    fn the_chat_input_trims_to_the_width_limit() {
        let measure = |t: &str| t.chars().count() as f32 * 10.0;
        // 130 limit -> 120 px; 20 chars (200 px) shrink one at a time to 12.
        let mut chat = ChatMonitor::default();
        chat.text = "a".repeat(20);
        chat.trim_input_width(130, measure);
        assert_eq!(chat.text.chars().count(), 12);
        // Already inside the limit: untouched.
        chat.text = "abc".into();
        chat.trim_input_width(130, measure);
        assert_eq!(chat.text, "abc");
        // A pathological measure removes (int)(excess)/100 extra units.
        let huge = |_: &str| 5000.0;
        chat.text = "abcde".into();
        chat.trim_input_width(130, huge);
        assert!(chat.text.is_empty(), "the 48-unit removal empties it");
        // Empty text never loops.
        chat.text.clear();
        chat.trim_input_width(130, measure);
        assert!(chat.text.is_empty());
    }

    /// `ChatMessageContainer.Refresh` (`:60-77`) + `Utils.WordwrapStringSmart`
    /// (`Utils.cs:840-858`): a long line wraps into several rows at the width
    /// limit; the unprepared container still draws one flat row.
    #[test]
    fn chat_lines_wrap_at_the_width_limit() {
        let mut chat = ChatMonitor::default();
        chat.open = true;
        chat.new_text("aaaa bbbb cccc", COLOR_DEATH);
        // The C# `_prepared` latch: before `Refresh` the container is one row.
        assert_eq!(chat.visible_lines(true).count(), 1);
        chat.prepare_wrap(None, 80);
        assert_eq!(chat.messages[0].line_count(), 2);
        // `GetSnippetWithInversedIndex` (`ChatMessageContainer.cs:54-58`):
        // row 0 is the LAST wrapped line (the bottom screen row), so the
        // drawn order is bottom-up: "cccc" first, then "aaaa bbbb ".
        let rows: Vec<_> = chat.visible_lines(true).map(|r| r.text).collect();
        assert_eq!(rows, ["cccc", "aaaa bbbb "]);
        // A wider limit folds it back to one row.
        chat.prepare_wrap(None, 400);
        assert_eq!(chat.messages[0].line_count(), 1);
        assert_eq!(chat.visible_lines(true).count(), 1);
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
        let shown: Vec<_> = chat.visible_lines(true).map(|r| r.text).collect();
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
        let shown: Vec<_> = chat.visible_lines(true).map(|r| r.text).collect();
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
}
