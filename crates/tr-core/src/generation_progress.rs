//! The worldgen progress feed — the port of `Terraria.WorldBuilding.
//! GenerationProgress` (`GenerationProgress.cs:1-92`), the object
//! `WorldGenerator` hands every pass (`WorldGenerator.cs:498-509`) and
//! `UIWorldLoad` reads (`UIWorldLoad.cs:69-91`).
//!
//! The weighted-progress math is verbatim: `TotalProgress` is
//! `(Value * CurrentPassWeight + _totalWeightedProgress) / TotalWeight`
//! (`:59-69`), `Start(weight)` resets the pass value (`:81-85`), `End()`
//! banks the pass weight (`:87-91`). The `Message` setter's `%` →
//! `{0:0.0%}` substitution (`:23`) and the getter's `string.Format`
//! (`:19`) are ported as [`GenerationProgress::message`] over
//! [`format_percent`].

use crate::localization::GameCulture;

/// `CultureInfo.NumberDecimalSeparator` for a shipped `GameCulture`:
/// `LanguageManager.SetLanguage` applies the game culture as
/// `Thread.CurrentThread.CurrentCulture` (`LanguageManager.cs:95-98`), so
/// `string.Format(_message, Value)` renders `{0:0.0%}` with `,` on
/// de-DE/it-IT/fr-FR/es-ES/ru-RU/pt-BR/pl-PL and `.` elsewhere (the same
/// split as `ui/manage_controls.rs::culture_decimal_separator`).
pub fn decimal_separator(culture: GameCulture) -> char {
    match culture {
        GameCulture::German
        | GameCulture::Italian
        | GameCulture::French
        | GameCulture::Spanish
        | GameCulture::Russian
        | GameCulture::Portuguese
        | GameCulture::Polish => ',',
        _ => '.',
    }
}

/// `.NET`'s custom numeric format `"0.0%"` as `GenerationProgress.Message`
/// and `UIWorldLoad.GetStatusText` (`UIWorldLoad.cs:133-135`) print it:
/// the value ×100, one decimal place, a `%` suffix, rounded half-away-from-zero
/// on the double's shortest round-trip decimal digits (not on the binary
/// product `value * 100.0 * 10.0`, which drifts at midpoints like `0.0055`).
/// The decimal separator is en-US `.` (the default culture); callers with
/// an active language pass it through [`format_percent_for_culture`].
pub fn format_percent(value: f64) -> String {
    format_percent_for_culture(value, GameCulture::DEFAULT)
}

/// [`format_percent`] with the active culture's `NumberDecimalSeparator`
/// (`GenerationProgress.cs:19`'s `string.Format`): e.g. `0.425` renders
/// `"42.5%"` on en-US but `"42,5%"` on de-DE.
pub fn format_percent_for_culture(value: f64, culture: GameCulture) -> String {
    let text = format_percent_digits(value);
    if decimal_separator(culture) == ',' {
        format!("{}%", text.replace('.', ","))
    } else {
        format!("{text}%")
    }
}

/// `"0.0%"` on the double's shortest round-trip decimal digits: shift the
/// point two places right (×100), round the tenths digit half away from zero
/// on the hundredths digit, re-insert the `.`. Matches .NET's custom percent
/// format, which works from the decimal digit string, not the binary product.
fn format_percent_digits(value: f64) -> String {
    let s = format!("{value}");
    let (sign, body) = match s.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", s.as_str()),
    };
    let (int_part, frac_part) = body.split_once('.').unwrap_or((body, ""));
    let mut digits: Vec<u8> = int_part.bytes().chain(frac_part.bytes()).collect();
    // `point` digits sit before the shifted decimal point.
    let mut point = int_part.len() + 2;
    if digits.len() < point + 2 {
        digits.resize(point + 2, b'0');
    }
    if digits[point + 1] >= b'5' {
        let mut i = point;
        loop {
            if digits[i] < b'9' {
                digits[i] += 1;
                break;
            }
            digits[i] = b'0';
            if i == 0 {
                digits.insert(0, b'1');
                point += 1;
                break;
            }
            i -= 1;
        }
    }
    let lead = digits[..point]
        .iter()
        .position(|&d| d != b'0')
        .unwrap_or(point.saturating_sub(1));
    let mut text = String::from(sign);
    text.push_str(std::str::from_utf8(&digits[lead..point]).unwrap_or("0"));
    text.push('.');
    text.push(char::from(digits[point]));
    text
}

/// `GenerationProgress` (`GenerationProgress.cs:3-92`).
#[derive(Clone, Debug)]
pub struct GenerationProgress {
    /// `_message` (`:5`) — the raw template, `%` already substituted to
    /// `{0:0.0%}` by the setter (`:23`).
    message: String,
    /// `_value` (`:7`) — the current pass's 0..1 progress.
    value: f64,
    /// `_totalWeightedProgress` (`:9`) — the banked weight of every
    /// completed pass.
    total_weighted_progress: f64,
    /// `TotalWeight` (`:11`) — the sum of every enabled pass's weight
    /// (`WorldGenerator.cs:426`).
    pub total_weight: f64,
    /// `CurrentPassWeight` (`:13`, default 1.0).
    pub current_pass_weight: f64,
}

impl Default for GenerationProgress {
    fn default() -> Self {
        Self::new()
    }
}

impl GenerationProgress {
    /// The C# field initializers: `_message = ""`, `CurrentPassWeight =
    /// 1.0` (`GenerationProgress.cs:5-13`), the rest zero.
    pub fn new() -> Self {
        GenerationProgress {
            message: String::new(),
            value: 0.0,
            total_weighted_progress: 0.0,
            total_weight: 0.0,
            current_pass_weight: 1.0,
        }
    }

    /// `Message`'s getter (`:15-20`) under the default culture: `string.Format(
    /// _message, Value)` — every `{0:0.0%}` token prints the current value as
    /// a percentage. Callers holding the active game language use
    /// [`Self::message_for_culture`].
    pub fn message(&self) -> String {
        self.message_for_culture(GameCulture::DEFAULT)
    }

    /// `Message`'s getter (`:15-20`) with an explicit thread culture: the
    /// `{0:0.0%}` decimal separator follows `culture` (`LanguageManager.cs:95-98`
    /// assigns the game culture to `Thread.CurrentThread.CurrentCulture`).
    pub fn message_for_culture(&self, culture: GameCulture) -> String {
        self.message
            .replace("{0:0.0%}", &format_percent_for_culture(self.value, culture))
    }

    /// `Message`'s setter (`:21-24`): `value.Replace("%", "{0:0.0%}")`.
    pub fn set_message(&mut self, value: &str) {
        self.message = value.replace('%', "{0:0.0%}");
    }

    /// `MessageNoFormatting`'s getter (`:27-32`) — the raw template.
    pub fn message_no_formatting(&self) -> &str {
        &self.message
    }

    /// `MessageNoFormatting`'s setter (`:33-36`) — no substitution.
    pub fn set_message_no_formatting(&mut self, value: &str) {
        self.message = value.to_string();
    }

    /// `Value`'s getter (`:39-44`).
    pub fn value(&self) -> f64 {
        self.value
    }

    /// `Value`'s setter (`:45-48`): `Utils.Clamp(value, 0.0, 1.0)`.
    pub fn set_value(&mut self, value: f64) {
        self.value = value.clamp(0.0, 1.0);
    }

    /// `TotalWeightedProgress`'s setter (`:51-57`) — write-only in the C#.
    pub fn set_total_weighted_progress(&mut self, value: f64) {
        self.total_weighted_progress = value;
    }

    /// `TotalProgress` (`:59-69`): zero while `TotalWeight == 0`, else
    /// `(Value * CurrentPassWeight + _totalWeightedProgress) / TotalWeight`.
    pub fn total_progress(&self) -> f64 {
        if self.total_weight == 0.0 {
            return 0.0;
        }
        (self.value * self.current_pass_weight + self.total_weighted_progress) / self.total_weight
    }

    /// `Set(double value)` (`:71-74`).
    pub fn set(&mut self, value: f64) {
        self.set_value(value);
    }

    /// `Set(double value, double min, double max)` (`:76-79`):
    /// `Value = min + value * (max - min)` (the clamp rides the setter).
    pub fn set_range(&mut self, value: f64, min: f64, max: f64) {
        self.set_value(min + value * (max - min));
    }

    /// `Start(double weight)` (`:81-85`): the pass weight lands and the
    /// value resets — the raw field write, no clamp (the C# writes
    /// `_value` directly).
    pub fn start(&mut self, weight: f64) {
        self.current_pass_weight = weight;
        self.value = 0.0;
    }

    /// `End()` (`:87-91`): bank the pass weight, reset the value.
    pub fn end(&mut self) {
        self.total_weighted_progress += self.current_pass_weight;
        self.value = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `TotalProgress`'s formula and zero-weight guard
    /// (`GenerationProgress.cs:59-69`).
    #[test]
    fn s1_e_17_total_progress_is_the_weighted_fraction() {
        let mut p = GenerationProgress::new();
        // TotalWeight == 0 → 0.0 regardless of the value.
        p.set(1.0);
        assert_eq!(p.total_progress(), 0.0);
        p.total_weight = 100.0;
        p.start(10.0);
        p.set(0.5);
        // (0.5 * 10 + 0) / 100
        assert_eq!(p.total_progress(), 0.05);
        p.set_total_weighted_progress(40.0);
        // (0.5 * 10 + 40) / 100
        assert_eq!(p.total_progress(), 0.45);
    }

    /// `Start`/`End`'s reset-and-bank pair (`:81-91`) — the
    /// `WorldGenerator.RunPass` bookends (`WorldGenerator.cs:500/:509`).
    #[test]
    fn s1_e_17_start_and_end_bank_the_pass_weight() {
        let mut p = GenerationProgress::new();
        p.total_weight = 30.0;
        p.start(10.0);
        assert_eq!(p.current_pass_weight, 10.0);
        assert_eq!(p.value(), 0.0);
        p.set(0.9);
        p.end();
        assert_eq!(p.value(), 0.0);
        assert_eq!(p.total_progress(), 10.0 / 30.0);
        p.start(20.0);
        p.set(0.25);
        // (0.25 * 20 + 10) / 30
        assert!((p.total_progress() - 0.5).abs() < 1e-12);
        p.end();
        assert_eq!(p.total_progress(), 1.0);
    }

    /// `Value`'s clamp (`:47`) and `Set(value, min, max)`'s remap (`:78`).
    #[test]
    fn s1_e_17_value_clamps_and_the_range_set_remaps() {
        let mut p = GenerationProgress::new();
        p.set(-0.5);
        assert_eq!(p.value(), 0.0);
        p.set(1.5);
        assert_eq!(p.value(), 1.0);
        p.set_range(0.5, 0.2, 0.8);
        assert!((p.value() - 0.5).abs() < 1e-12);
        // The remap clamps through the same setter.
        p.set_range(2.0, 0.2, 0.8);
        assert_eq!(p.value(), 1.0);
    }

    /// The `Message` setter's `%` substitution (`:23`) and the getter's
    /// `string.Format` (`:19`); `MessageNoFormatting` stays raw (`:27-36`).
    #[test]
    fn s1_e_17_message_formats_the_percent_token() {
        let mut p = GenerationProgress::new();
        p.set_message("Generating terrain (%)");
        assert_eq!(p.message_no_formatting(), "Generating terrain ({0:0.0%})");
        p.set(0.425);
        assert_eq!(p.message(), "Generating terrain (42.5%)");
        p.set_message_no_formatting("raw % stays");
        assert_eq!(p.message(), "raw % stays");
        // No token: the message passes through unchanged.
        p.set_message("Adding trees");
        assert_eq!(p.message(), "Adding trees");
    }

    /// `"0.0%"`'s one-decimal percentage shape, midpoints away from zero.
    #[test]
    fn s1_e_17_percent_format_matches_the_custom_specifier() {
        assert_eq!(format_percent(0.0), "0.0%");
        assert_eq!(format_percent(1.0), "100.0%");
        assert_eq!(format_percent(0.425), "42.5%");
        assert_eq!(format_percent(0.1234), "12.3%");
        assert_eq!(format_percent(0.1236), "12.4%");
        // 0.0005 → 0.05% → the midpoint rounds away from zero → 0.1%.
        assert_eq!(format_percent(0.0005), "0.1%");
        // Midpoints on the shortest decimal digits (0.0055 → 0.55% → 0.6%);
        // the binary product 0.0055 * 100.0 * 10.0 is 5.499999999999999 and
        // would round low.
        assert_eq!(format_percent(0.0055), "0.6%");
        assert_eq!(format_percent(0.0295), "3.0%");
        assert_eq!(format_percent(0.0515), "5.2%");
    }

    /// `GenerationProgress.cs:19`'s `string.Format` reads the thread culture
    /// (`LanguageManager.cs:95-98`): `{0:0.0%}` prints `42,5%` on de-DE and
    /// `42.5%` on en-US/zh-Hans/ja-JP/ko-KR/zh-Hant.
    #[test]
    fn the_percent_format_follows_the_active_culture_separator() {
        assert_eq!(format_percent(0.425), "42.5%");
        for culture in [
            GameCulture::German,
            GameCulture::Italian,
            GameCulture::French,
            GameCulture::Spanish,
            GameCulture::Russian,
            GameCulture::Portuguese,
            GameCulture::Polish,
        ] {
            assert_eq!(
                format_percent_for_culture(0.425, culture),
                "42,5%",
                "{culture:?} uses the comma separator"
            );
            assert_eq!(format_percent_for_culture(0.0, culture), "0,0%");
            assert_eq!(format_percent_for_culture(1.0, culture), "100,0%");
        }
        for culture in [
            GameCulture::English,
            GameCulture::Chinese,
            GameCulture::Japanese,
            GameCulture::Korean,
            GameCulture::ChineseTraditional,
        ] {
            assert_eq!(
                format_percent_for_culture(0.425, culture),
                "42.5%",
                "{culture:?} uses the dot separator"
            );
        }
        let mut p = GenerationProgress::new();
        p.set_message("Generating terrain (%)");
        p.set(0.425);
        assert_eq!(p.message(), "Generating terrain (42.5%)");
        assert_eq!(
            p.message_for_culture(GameCulture::German),
            "Generating terrain (42,5%)"
        );
    }
}
