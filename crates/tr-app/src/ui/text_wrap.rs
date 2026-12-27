//! Word wrapping — `ReLogic.Text.WrappedTextBuilder`
//! (`WrappedTextBuilder.cs:1-171`) + `StringReaderWrapExtension`
//! (`StringReaderWrapExtension.cs:1-132`), reached through
//! `DynamicSpriteFont.CreateWrappedText` (`DynamicSpriteFont.cs:329-341`)
//! and `Utils.WordwrapString` (`Utils.cs:874-881`). The research/37 gap:
//! before this module no `wrap` helper existed in `crates/`, so long
//! labels/tooltips could not wrap like the original.
//!
//! The culture rules ride `Language.ActiveCulture.CultureInfo` — the port
//! maps it to [`GameCulture`] (`tr-core/localization/culture.rs`); only the
//! two Chinese cultures take the `BreaksBetweenMostGlyphs` branch
//! (`StringReaderWrapExtension.cs:44-51`).
//!
//! Glyph metrics: `GlyphMetrics.FromKerningData(Kerning.X/Y/Z)`
//! (`GlyphMetrics.cs:24-27`) — `KernedWidth = X+Y+Z`,
//! `KernedWidthOnNewLine = max(0,X)+Y+Z` (`:13-15`). The port measures
//! through the retail `Mouse_Text` sheet ([`assets::UiFont`]); the bitmap
//! fallback estimates 8 px per char (the same recorded stand-in
//! `npc_chat::panel_lines` carries — docs/ANALYSIS.md).

use tr_core::localization::GameCulture;

use crate::assets::{FontGlyph, UiFont};

/// The two UTF-16 code units the walker compares literally (C# `char`
/// constants `'\n'` / `'\r'`).
const LF: u16 = b'\n' as u16;
const CR: u16 = b'\r' as u16;

/// `DynamicSpriteFont.GetCharacterData(char)` (`DynamicSpriteFont.cs:267-270`):
/// a UTF-16 code unit looks up its BMP scalar; a lone surrogate (the two
/// units a non-BMP scalar splits into, `text[i]` in ReLogic) misses the table
/// and maps to the default glyph (`self.fallback`).
fn glyph_for_unit(font: Option<&UiFont>, u: u16) -> Option<&FontGlyph> {
    let f = font?;
    char::from_u32(u as u32)
        .and_then(|c| f.glyphs.get(&c))
        .or_else(|| f.glyphs.get(&f.fallback))
}

/// `GlyphMetrics.KernedWidth` (`GlyphMetrics.cs:13`): X+Y+Z.
fn kerned_width(font: Option<&UiFont>, u: u16) -> f32 {
    match glyph_for_unit(font, u) {
        Some(g) => g.kerning[0] + g.kerning[1] + g.kerning[2],
        None => 8.0,
    }
}

/// `GlyphMetrics.KernedWidthOnNewLine` (`GlyphMetrics.cs:15`):
/// `max(0, X) + Y + Z`.
fn kerned_width_new_line(font: Option<&UiFont>, u: u16) -> f32 {
    match glyph_for_unit(font, u) {
        Some(g) => g.kerning[0].max(0.0) + g.kerning[1] + g.kerning[2],
        None => 8.0,
    }
}

/// `DynamicSpriteFont.CharacterSpacing` (`DynamicSpriteFont.cs:49`) — the
/// bitmap fallback has no spacing.
fn char_spacing(font: Option<&UiFont>) -> f32 {
    font.map_or(0.0, |f| f.spacing)
}

/// `StringReaderWrapExtension.BreaksBetweenMostGlyphs` (`:44-51`): the
/// zh-Hans/zh-Hant LCIDs only.
fn breaks_between_most_glyphs(culture: GameCulture) -> bool {
    matches!(
        culture,
        GameCulture::Chinese | GameCulture::ChineseTraditional
    )
}

/// `StringReaderWrapExtension.IsIgnoredCharacter` (`:53-60`): control
/// characters below ' ' except '\n'. UTF-16 code units: a surrogate is
/// `> ' '`, i.e. a Word unit like any non-control `char`.
fn is_ignored(u: u16) -> bool {
    u < b' ' as u16 && u != LF
}

/// `StringReaderWrapExtension.GetModeForCharacter` (`:79-97`) — the four
/// scan modes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ScanMode {
    Space,
    NewLine,
    Word,
    None,
}

fn mode_for(u: u16) -> ScanMode {
    if is_ignored(u) {
        return ScanMode::None;
    }
    match u {
        LF => ScanMode::NewLine,
        0x20 | 0x2009 | 0x200A | 0x200B => ScanMode::Space,
        _ => ScanMode::Word,
    }
}

/// Membership in a BMP `char` set for one UTF-16 code unit (a surrogate is
/// never a member of the C# `string.Contains(char)` tables).
fn contains_unit(set: &str, u: u16) -> bool {
    char::from_u32(u as u32).is_some_and(|c| set.contains(c))
}

/// `InvalidCharactersForLineStart` (`StringReaderWrapExtension.cs:32`) —
/// glyphs that may not START a line (closing punctuation &c.).
const INVALID_LINE_START: &str = "!%),.:;?]}¢°·'\"†‡›℃∶、。〃〆〕〗〞﹚﹜！＂％＇），．：；？！］｝～ \n!),.:;?]}¢·–— '\"• 、。〆〞〕〉》」︰︱︲\u{fe33}﹐﹑﹒\u{fe53}﹔﹕﹖﹘﹚﹜！），．：；？︶︸︺︼︾﹀﹂﹗］｜｝､";

/// `InvalidCharactersForLineEnd` (`:34`) — glyphs that may not END a line
/// (opening punctuation &c.).
const INVALID_LINE_END: &str =
    "$(£¥·'\"〈《「『【〔〖〝﹙﹛＄（．［｛￡￥([{£¥'\"‵〈《「『〔〝\u{fe34}﹙﹛（｛︵︷︹︻︽︿﹁﹃\u{fe4f}";

/// `WordTerminators` (`:36`) — the CJK sentence ends that allow a break in
/// the non-Chinese branch.
const WORD_TERMINATORS: &str = "！，。、：？";

/// `Numeric` (`:38`) — digit runs (with ',' and '.') stay together in the
/// Chinese branch.
const NUMERIC: &str = "0123456789,.";

/// `StringReaderWrapExtension.CanBreakBetween` (`:62-77`) over UTF-16 code
/// units (`char` in C# is one code unit).
fn can_break_between(prev: u16, next: u16, culture: GameCulture) -> bool {
    if breaks_between_most_glyphs(culture) {
        if contains_unit(NUMERIC, prev) && contains_unit(NUMERIC, next) {
            return false;
        }
        if !contains_unit(INVALID_LINE_END, prev) {
            return !contains_unit(INVALID_LINE_START, next);
        }
        return false;
    }
    contains_unit(WORD_TERMINATORS, prev)
}

/// `StringReaderWrapExtension.ReadUntilBreakable` (`:99-131`): consume the
/// next non-breaking token — a run of one scan mode, split further where
/// `CanBreakBetween` allows. Ignored characters are skipped mid-scan; the
/// caller handles '\n' itself (the `Peek() == 10` arm, `Build` `:157-161`).
fn read_until_breakable(chars: &[u16], pos: &mut usize, culture: GameCulture) -> Vec<u16> {
    let mut out = Vec::new();
    let mut c = chars[*pos];
    let mut mode = ScanMode::None;
    // `reader.Peek() > 0` (`:104`): a NUL ends the scan like the stream end.
    while *pos < chars.len() && chars[*pos] != 0 {
        if is_ignored(chars[*pos]) {
            *pos += 1;
            continue;
        }
        let prev = c;
        c = chars[*pos];
        let prev_mode = mode;
        mode = mode_for(c);
        if !out.is_empty() && prev_mode != mode {
            return out;
        }
        if out.is_empty() {
            out.push(chars[*pos]);
            *pos += 1;
            continue;
        }
        if can_break_between(prev, c, culture) {
            return out;
        }
        out.push(chars[*pos]);
        *pos += 1;
    }
    out
}

/// `WrappedTextBuilder.NonBreakingText` (`WrappedTextBuilder.cs:9-48`):
/// the token's plain width (spacing between every char), its first-char
/// new-line width delta, and the all-spaces flag.
struct NonBreakingText {
    text: Vec<u16>,
    width: f32,
    width_on_new_line: f32,
    is_whitespace: bool,
}

impl NonBreakingText {
    fn new(font: Option<&UiFont>, text: Vec<u16>) -> Self {
        let mut width = 0.0;
        let mut delta = 0.0;
        let mut is_whitespace = true;
        let spacing = char_spacing(font);
        for (i, u) in text.iter().copied().enumerate() {
            if i == 0 {
                // `:33` — KernedWidthOnNewLine − KernedWidth.
                delta = kerned_width_new_line(font, u) - kerned_width(font, u);
            } else {
                width += spacing;
            }
            width += kerned_width(font, u);
            if u != b' ' as u16 {
                is_whitespace = false;
            }
        }
        Self {
            text,
            width,
            width_on_new_line: width + delta,
            is_whitespace,
        }
    }
}

/// The builder state (`WrappedTextBuilder.cs:50-71`): the completed text,
/// the working line and its measured width. `firstLineOffset` seeds the
/// working width in the ctor (`:64-71`); `ChatManager.LayoutSnippets`
/// passes the live pen X there (`ChatManager.cs:153`).
struct WrappedTextBuilder<'a> {
    font: Option<&'a UiFont>,
    culture: GameCulture,
    max_width: f32,
    completed: Vec<u16>,
    working: Vec<u16>,
    working_width: f32,
    first_line: bool,
}

impl<'a> WrappedTextBuilder<'a> {
    fn new(
        font: Option<&'a UiFont>,
        culture: GameCulture,
        max_width: f32,
        first_line_offset: f32,
    ) -> Self {
        Self {
            font,
            culture,
            max_width,
            completed: Vec::new(),
            working: Vec::new(),
            working_width: first_line_offset,
            first_line: true,
        }
    }

    /// `CommitWorkingLine` (`:73-83`).
    fn commit_working_line(&mut self) {
        if !self.first_line {
            self.completed.push(LF);
        }
        self.working_width = 0.0;
        self.completed.extend(self.working.iter().copied());
        self.working.clear();
        self.first_line = false;
    }

    /// `FinishPartialLine` (`:85-91`).
    fn finish_partial_line(&mut self) {
        if self.working_width > 0.0 {
            self.commit_working_line();
        }
    }

    /// `Append` (`:93-115`): fit the token on the working line (spacing
    /// before it when the line is non-empty), else commit the partial line
    /// and start fresh — dropping a whitespace-only token, hard-breaking an
    /// over-wide word.
    fn append(&mut self, token: NonBreakingText) {
        let spacing = char_spacing(self.font);
        let num = if self.working_width != 0.0 {
            self.working_width + spacing + token.width
        } else {
            token.width_on_new_line
        };
        if num <= self.max_width {
            self.working.extend(token.text.iter().copied());
            self.working_width = num;
            return;
        }
        self.finish_partial_line();
        if !token.is_whitespace {
            if token.width_on_new_line <= self.max_width {
                self.working.extend(token.text.iter().copied());
                self.working_width = token.width_on_new_line;
            } else {
                self.append_with_hard_breaks(&token.text);
            }
        }
    }

    /// `AppendWithHardBreaks` (`:117-149`): unit-by-unit for a word wider
    /// than the whole line. Non-Chinese cultures hyphenate: push back
    /// trailing units until the line + '-' fits (keeping >1 unit), append
    /// '-', commit, and retry the pushed-back unit (`i--` twice).
    fn append_with_hard_breaks(&mut self, text: &[u16]) {
        let chars: Vec<u16> = text.to_vec();
        let spacing = char_spacing(self.font);
        let hyphen_w = kerned_width(self.font, b'-' as u16);
        // The C#'s `i` is a signed int — the two `i--` push-backs can take
        // it to −1 before the loop's `i++` re-reads char 0; the port keeps
        // the signed walk (a usize would underflow on the narrow-glyph
        // edge where the hyphen alone busts the width).
        let mut i: isize = 0;
        while (i as usize) < chars.len() {
            let c = chars[i as usize];
            let num = if !self.working.is_empty() {
                self.working_width + spacing + kerned_width(self.font, c)
            } else {
                kerned_width_new_line(self.font, c)
            };
            if num <= self.max_width {
                self.working.push(c);
                self.working_width = num;
            } else if self.working.len() > 1 && !breaks_between_most_glyphs(self.culture) {
                self.working_width += spacing + hyphen_w;
                while self.working.len() > 1 && self.working_width > self.max_width {
                    let last = *self.working.last().unwrap();
                    self.working_width -= spacing + kerned_width(self.font, last);
                    self.working.pop();
                    i -= 1;
                }
                self.working.push(b'-' as u16);
                self.finish_partial_line();
                i -= 1;
            } else {
                self.finish_partial_line();
                self.working.push(c);
                self.working_width = kerned_width_new_line(self.font, c);
            }
            i += 1;
        }
    }

    /// `Build` (`:151-170`): '\n' commits the working line, everything else
    /// flows through `ReadUntilBreakable` tokens.
    ///
    /// The walk is over UTF-16 code units (`text[i]` in `WrappedTextBuilder`)
    /// like C#; a lone surrogate at a Chinese break would be unpaired in the
    /// C# `StringBuilder`, while Rust `String` must stay valid UTF-8, so the
    /// final decode substitutes U+FFFD for an unpaired half.
    fn build(mut self, text: &str) -> String {
        let chars: Vec<u16> = text.encode_utf16().collect();
        let mut pos = 0usize;
        // `stringReader.Peek() > 0` (`:155`): NUL ends the build too.
        while pos < chars.len() && chars[pos] != 0 {
            if chars[pos] == LF {
                pos += 1;
                self.commit_working_line();
            } else {
                let token = read_until_breakable(&chars, &mut pos, self.culture);
                self.append(NonBreakingText::new(self.font, token));
            }
        }
        self.commit_working_line();
        String::from_utf16_lossy(&self.completed)
    }
}

/// `DynamicSpriteFont.CreateWrappedText(text, maxWidth, culture)`
/// (`DynamicSpriteFont.cs:245-247` → `:251-257`): `maxWidth <= 0` returns the
/// text unchanged; otherwise the builder's wrapped string ('\n'-separated).
pub(crate) fn create_wrapped_text(
    font: Option<&UiFont>,
    text: &str,
    max_width: f32,
    culture: GameCulture,
) -> String {
    create_wrapped_text_offset(font, text, 1.0, max_width, 0.0, culture)
}

/// `DynamicSpriteFont.CreateWrappedText(text, scale, maxWidth, firstLineOffset,
/// culture)` (`DynamicSpriteFont.cs:235-241`) → `CreateWrappedText(text,
/// maxWidth / scale, firstLineOffset, culture)` (`:251-257`, reached from
/// `ChatManager.LayoutSnippets` `:153`): `scale == 0` reads as 1, the limit is
/// divided by the scale, the `maxWidth <= 0` guard runs after the division, and
/// the builder is seeded with `first_line_offset` as the first line's working
/// width (`WrappedTextBuilder.cs:12-18`). A token that does not fit after the
/// pen offset commits the empty first line and moves whole to the next row at
/// the full limit (`:44-72`).
pub(crate) fn create_wrapped_text_offset(
    font: Option<&UiFont>,
    text: &str,
    scale: f32,
    max_width: f32,
    first_line_offset: f32,
    culture: GameCulture,
) -> String {
    let scale = if scale == 0.0 { 1.0 } else { scale };
    let max_width = max_width / scale;
    if max_width <= 0.0 {
        return text.to_string();
    }
    WrappedTextBuilder::new(font, culture, max_width, first_line_offset).build(text)
}

/// `Utils.WordwrapString(text, font, maxWidth, maxLines, out lineAmount)`
/// (`Utils.cs:874-881`): `CreateWrappedText` split on '\n', the first
/// `min(len, maxLines)` rows copied into a `maxLines`-slot array — the tail
/// slots stay `None` (null in C#), plus the `lineAmount` out value.
#[allow(dead_code)] // d121's npc_chat::panel_lines consumer rides the d121 branch
pub(crate) fn wordwrap_string(
    font: Option<&UiFont>,
    text: &str,
    max_width: f32,
    max_lines: usize,
    culture: GameCulture,
) -> (Vec<Option<String>>, usize) {
    let wrapped = create_wrapped_text(font, text, max_width, culture);
    let mut array: Vec<Option<String>> = wrapped
        .split('\n')
        .take(max_lines)
        .map(|s| Some(s.to_string()))
        .collect();
    let line_amount = array.len();
    array.resize(max_lines, None);
    (array, line_amount)
}

/// `DynamicSpriteFont.MeasureString(text)` (`DynamicSpriteFont.cs:272-318`):
/// the full multi-line box — max line width, `LineSpacing` per row, the
/// per-line glyph `Padding.Height` floor (`:311`). [`FontGlyph::pad`] carries
/// the full `Padding` rectangle (`assets.rs::build_ui_font`), so `pad[3]` is
/// the `Padding.Height` the C# floors `zero.Y` with. Empty text measures
/// (0, 0) (`:274-277`).
pub(crate) fn measure_string(font: Option<&UiFont>, text: &str) -> (f32, f32) {
    if text.is_empty() {
        return (0.0, 0.0);
    }
    let Some(f) = font else {
        // The bitmap fallback: 8 px/unit, 8 px rows (the `panel_lines`
        // stand-in). Newlines split rows like the retail measure.
        let mut max_w = 0.0f32;
        let mut lines = 1usize;
        let mut cur = 0.0f32;
        for u in text.encode_utf16() {
            match u {
                LF => {
                    max_w = max_w.max(cur);
                    cur = 0.0;
                    lines += 1;
                }
                CR => {}
                _ => cur += 8.0,
            }
        }
        return (max_w.max(cur), lines as f32 * 8.0);
    };
    measure_retail(f, text)
}

/// The retail-sheet walk of [`measure_string`] — the `:278-317` loop over
/// UTF-16 code units (`text[i]` in C#).
fn measure_retail(f: &UiFont, text: &str) -> (f32, f32) {
    let mut x = 0.0f32;
    let mut y = f.line_spacing;
    let mut max_w = 0.0f32;
    let mut newlines = 0usize;
    let mut z = 0.0f32;
    let mut first = true;
    for u in text.encode_utf16() {
        match u {
            LF => {
                max_w = max_w.max(x + z.max(0.0));
                z = 0.0;
                x = 0.0;
                y = f.line_spacing;
                first = true;
                newlines += 1;
                continue;
            }
            CR => continue,
            _ => {}
        }
        let Some(g) = glyph_for_unit(Some(f), u) else { continue };
        // The drawing twin (`text.rs::font_width`): the first glyph's
        // left bearing is clamped (`KernedWidthOnNewLine`), later glyphs
        // carry the previous glyph's `z` and use the raw bearing
        // (`KernedWidth`) — never both, or the bearing counts twice.
        let mut bearing = g.kerning[0];
        if first {
            bearing = bearing.max(0.0);
        } else {
            x += f.spacing + z;
        }
        x += bearing + g.kerning[1];
        z = g.kerning[2];
        // `:311` — `zero.Y = max(zero.Y, Padding.Height)`. `FontGlyph.pad`
        // carries the whole `Padding` rectangle (`assets.rs::build_ui_font`),
        // so `pad[3]` is the `Padding.Height` the C# floors the line with.
        y = y.max(g.pad[3]);
        first = false;
    }
    x += z.max(0.0);
    y += newlines as f32 * f.line_spacing;
    (x.max(max_w), y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::FontGlyph;

    /// A synthetic font: every ASCII glyph 8 px wide (kerning (0, 8, 0)),
    /// spacing 0, line spacing 16 — the metrics arithmetic stays exact.
    fn flat_font() -> UiFont {
        let mut f = UiFont {
            line_spacing: 16.0,
            spacing: 0.0,
            fallback: '?',
            glyphs: Default::default(),
        };
        for c in ' '..='~' {
            f.glyphs.insert(
                c,
                FontGlyph {
                    uv: [0.0; 4],
                    w: 8.0,
                    h: 12.0,
                    pad: [0.0; 4],
                    kerning: [0.0, 8.0, 0.0],
                    layer: 1,
                },
            );
        }
        f
    }

    /// `WrappedTextBuilder.Append` (`:93-115`): greedy word fit — "aaaa
    /// bbbb" at 40 px (5 chars) commits "aaaa " (the space token fitted,
    /// `:96-100`) then wraps "bbbb".
    #[test]
    fn words_wrap_at_the_measured_width() {
        let f = flat_font();
        assert_eq!(
            create_wrapped_text(Some(&f), "aaaa bbbb", 40.0, GameCulture::English),
            "aaaa \nbbbb"
        );
        // Exactly-fitting lines stay whole (`num <= maxWidth`, `:96`).
        assert_eq!(
            create_wrapped_text(Some(&f), "aa bb", 40.0, GameCulture::English),
            "aa bb"
        );
    }

    /// `AppendWithHardBreaks` (`:117-149`): an over-wide word hyphenates —
    /// "aaaaaaaaaa" (10 chars) at 40 px keeps 4 chars + '-' (5×8 = 40).
    #[test]
    fn long_words_hard_break_with_a_hyphen() {
        let f = flat_font();
        assert_eq!(
            create_wrapped_text(Some(&f), "aaaaaaaaaa", 40.0, GameCulture::English),
            "aaaa-\naaaa-\naa"
        );
    }

    /// `Build` (`:157-161`): explicit newlines commit rows; trailing
    /// newlines keep the empty tail row (`CommitWorkingLine` runs once
    /// more at `:168`).
    #[test]
    fn explicit_newlines_commit_rows() {
        let f = flat_font();
        assert_eq!(
            create_wrapped_text(Some(&f), "one\ntwo", 1000.0, GameCulture::English),
            "one\ntwo"
        );
        assert_eq!(
            create_wrapped_text(Some(&f), "a\n", 1000.0, GameCulture::English),
            "a\n"
        );
    }

    /// `Utils.WordwrapString` (`Utils.cs:874-881`): the maxLines cap, the
    /// `lineAmount` out value and the null tail slots (`None`).
    #[test]
    fn wordwrap_caps_the_line_count() {
        let f = flat_font();
        let many = "line\n".repeat(30);
        let (rows, line_amount) =
            wordwrap_string(Some(&f), &many, 460.0, 10, GameCulture::English);
        assert_eq!(line_amount, 10);
        assert_eq!(rows.len(), 10);
        assert!(rows.iter().all(Option::is_some));
        // Fewer rows than maxLines: lineAmount counts the filled ones, the
        // rest of the fixed maxLines array stays null (`None`).
        let (short, short_amount) =
            wordwrap_string(Some(&f), "one\ntwo", 460.0, 10, GameCulture::English);
        assert_eq!(short_amount, 2);
        assert_eq!(short.len(), 10);
        assert_eq!(short[0].as_deref(), Some("one"));
        assert_eq!(short[1].as_deref(), Some("two"));
        assert!(short[2..].iter().all(Option::is_none));
    }

    /// The Chinese branch (`CanBreakBetween`, `:64-75`): CJK text breaks
    /// between glyphs, digits stay glued.
    #[test]
    fn chinese_breaks_between_glyphs_but_not_digits() {
        let mut f = flat_font();
        // The CJK glyphs join the flat 8 px table (the retail sheet carries
        // them; the synthetic stand-in keeps the arithmetic exact).
        for c in "你好世界啊".chars() {
            f.glyphs.insert(
                c,
                FontGlyph {
                    uv: [0.0; 4],
                    w: 8.0,
                    h: 12.0,
                    pad: [0.0; 4],
                    kerning: [0.0, 8.0, 0.0],
                    layer: 1,
                },
            );
        }
        // 4 chars fit at 32 px; the 5th wraps.
        assert_eq!(
            create_wrapped_text(Some(&f), "你好世界啊", 32.0, GameCulture::Chinese),
            "你好世界\n啊"
        );
        // The digit run "12345" never splits (Numeric, `:66-69`) — it
        // hard-breaks WITHOUT a hyphen in the Chinese branch (`:129`).
        assert_eq!(
            create_wrapped_text(Some(&f), "12345", 32.0, GameCulture::Chinese),
            "1234\n5"
        );
    }

    /// `WrappedTextBuilder` `firstLineOffset` (`WrappedTextBuilder.cs:64-71`):
    /// the pen offset seeds the working width; a token that does not fit
    /// next to it commits the (empty) first line and moves whole to the next
    /// row at the full maxWidth (c4609).
    #[test]
    fn first_line_offset_wraps_at_the_full_width_on_the_next_row() {
        let f = flat_font();
        // 64 px pen + "hello" (40 px) > 80: empty first line, word intact.
        assert_eq!(
            create_wrapped_text_offset(Some(&f), "hello", 1.0, 80.0, 64.0, GameCulture::English),
            "\nhello"
        );
        // The offset counts toward the first token's fit: 24 + 40 <= 80.
        assert_eq!(
            create_wrapped_text_offset(Some(&f), "hello", 1.0, 80.0, 24.0, GameCulture::English),
            "hello"
        );
        // Scale divides only maxWidth (`DynamicSpriteFont.cs:235-241`): at
        // scale 2 the 80 px limit becomes 40 px, so "aaaa bbbb" wraps like
        // the 40 px case; scale 0 reads as 1 (`:237-240`).
        assert_eq!(
            create_wrapped_text_offset(Some(&f), "aaaa bbbb", 2.0, 80.0, 0.0, GameCulture::English),
            "aaaa \nbbbb"
        );
        assert_eq!(
            create_wrapped_text_offset(Some(&f), "aaaa bbbb", 0.0, 40.0, 0.0, GameCulture::English),
            "aaaa \nbbbb"
        );
    }

    /// `MeasureString` (`:272-318`): two rows of "ab" measure (16, 32)
    /// with the flat font; empty text is (0, 0).
    #[test]
    fn measure_walks_rows_and_widths() {
        let f = flat_font();
        assert_eq!(measure_string(Some(&f), "ab\nab"), (16.0, 32.0));
        assert_eq!(measure_string(Some(&f), ""), (0.0, 0.0));
        // The bitmap fallback: 8 px/char, 8 px rows.
        assert_eq!(measure_string(None, "ab\nab"), (16.0, 16.0));
    }

    /// `CreateWrappedText`'s `maxWidth <= 0` guard (`:336-339`).
    #[test]
    fn nonpositive_width_returns_the_text() {
        assert_eq!(
            create_wrapped_text(None, "unchanged text", 0.0, GameCulture::English),
            "unchanged text"
        );
    }

    /// c2599 — ReLogic walks UTF-16 code units (`WrappedTextBuilder.cs:28-44`
    /// `text[i]`; `DynamicSpriteFont.cs:274,284`), so a non-BMP scalar is TWO
    /// fallback glyphs (its surrogate pair), not one `char`. U+1F600 is
    /// D83D DE00: both units miss the table and take the `'?'` fallback.
    #[test]
    fn non_bmp_scalars_count_as_two_utf16_units() {
        let f = flat_font();
        assert_eq!(measure_string(Some(&f), "😀"), (16.0, 16.0));
        // Two 8 px units fill a 16 px line exactly; the space token is
        // dropped once the line is full, so the pair stays intact per row.
        assert_eq!(
            create_wrapped_text(Some(&f), "😀 😀", 16.0, GameCulture::English),
            "😀\n😀"
        );
    }

    /// A08-0392 — the bitmap fallback measures UTF-16 code units (like the
    /// wrap builder and C# `MeasureString`), and the render fallback twin
    /// (`SpriteRenderer::push_text`/`text_width`) must count the same units so
    /// a non-BMP scalar advances 16 px in measure, width and draw alike.
    #[test]
    fn a08_0392_bitmap_fallback_counts_utf16_units() {
        // Two UTF-16 code units × 8 px, one 8 px fallback line.
        assert_eq!(measure_string(None, "😀"), (16.0, 8.0));
        let src = include_str!("../../../tr-render/src/sprite.rs");
        let push = src.split("pub fn push_text").nth(1).unwrap();
        let push = &push[..push.find("pub fn white_uv").unwrap()];
        assert!(push.contains("text.encode_utf16()"));
        assert!(!push.contains("text.chars()"));
        let width = src.split("pub fn text_width").nth(1).unwrap();
        let width = &width[..width.find("fn clear_ranges").unwrap()];
        assert!(width.contains("text.encode_utf16()"));
        assert!(!width.contains("text.chars()"));
    }

    /// `DynamicSpriteFont.cs:311` — `zero.Y = Math.Max(zero.Y, Padding.Height)`:
    /// the line-height floor is the glyph's `Padding.Height` (`FontGlyph.pad[3]`),
    /// not its drawn height `h` (c3818).
    #[test]
    fn measure_floors_the_line_height_with_padding_height() {
        let f = flat_font();
        // Flat font: h 12, pad [0; 4], line spacing 16 -> 16 per row.
        assert_eq!(measure_string(Some(&f), "a"), (8.0, 16.0));
        // A glyph with Padding.Height 20 (h stays 12) raises the row to 20.
        let mut padded = f.clone();
        padded.glyphs.insert(
            'W',
            FontGlyph {
                uv: [0.0; 4],
                w: 8.0,
                h: 12.0,
                pad: [0.0, 0.0, 8.0, 20.0],
                kerning: [0.0, 8.0, 0.0],
                layer: 1,
            },
        );
        assert_eq!(measure_string(Some(&padded), "W"), (8.0, 20.0));
        // Drawn height alone (h 30, Padding.Height 0) does NOT raise the floor.
        let mut drawn = f.clone();
        drawn.glyphs.insert(
            'T',
            FontGlyph {
                uv: [0.0; 4],
                w: 8.0,
                h: 30.0,
                pad: [0.0; 4],
                kerning: [0.0, 8.0, 0.0],
                layer: 1,
            },
        );
        assert_eq!(measure_string(Some(&drawn), "T"), (8.0, 16.0));
    }
}
