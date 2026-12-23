//! The `Lang.GetGlobalSubstitution` values, `VariableText` and the C#
//! `string.Format` clone used by the localized values.

/// One value of `Lang.GetGlobalSubstitution`.
#[derive(Clone, Debug, PartialEq)]
pub enum Substitution {
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(String),
}

impl Substitution {
    fn as_bool(&self) -> Option<bool> {
        match self {
            Substitution::Bool(b) => Some(*b),
            _ => None,
        }
    }

    fn display(&self) -> String {
        match self {
            Substitution::Bool(b) => if *b { "True" } else { "False" }.to_string(),
            Substitution::Int(i) => i.to_string(),
            // `string.Format` boxes the value and calls `double.ToString()`
            // (`VariableText.cs:109` -> `StringBuilder.AppendFormat`): Terraria
            // 1.4.6.2 runs on .NET Core, whose `double.ToString()` is the
            // shortest round-trippable string (`.NET Core 3.0+`), not the
            // .NET Framework `G15` and not Rust's fixed-notation `Display`.
            Substitution::Float(f) => format_net_double(*f),
            Substitution::Text(t) => t.clone(),
        }
    }
}

impl From<&str> for Substitution {
    fn from(v: &str) -> Self {
        Substitution::Text(v.to_string())
    }
}

impl From<String> for Substitution {
    fn from(v: String) -> Self {
        Substitution::Text(v)
    }
}

impl From<bool> for Substitution {
    fn from(v: bool) -> Self {
        Substitution::Bool(v)
    }
}

impl From<i64> for Substitution {
    fn from(v: i64) -> Self {
        Substitution::Int(v)
    }
}

impl From<f64> for Substitution {
    fn from(v: f64) -> Self {
        Substitution::Float(v)
    }
}

/// `VariableText`: a value that contains `{Name}` / `{?Name}` / `{?!Name}` tokens.
/// A bare `{!Name}` is not a token (the C# regex `{(?:\?!?)?...}` does not
/// allow it), so it stays in the output as plain text.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct VariableText {
    /// `<original>` (`ToString()`).
    original: String,
    /// `<format>` with variables rewritten to `{index}`.
    format: String,
    conditions: Vec<Condition>,
    variables: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
struct Condition {
    required_value: bool,
    name: String,
}

impl VariableText {
    /// `VariableText.TryCreate`, with the same `{(?!?)?([a-zA-Z][\w\.]*)}` shape
    /// (the leading char is ASCII; the `\w` body is the .NET Unicode word class
    /// `L*`, `Mn`, `Nd`, `Pc`, see [`is_net_word_char`]).
    pub(super) fn try_create(s: &str) -> Option<VariableText> {
        let chars: Vec<char> = s.chars().collect();
        let mut format = String::new();
        let mut variables: Vec<String> = Vec::new();
        let mut conditions: Vec<Condition> = Vec::new();
        let mut found = false;

        let mut i = 0;
        while i < chars.len() {
            if chars[i] == '{' {
                if let Some((marker, name, next)) = parse_substitution(&chars, i) {
                    found = true;
                    if !marker.is_empty() {
                        conditions.push(Condition {
                            required_value: marker == "?",
                            name,
                        });
                    } else {
                        let index = match variables.iter().position(|v| *v == name) {
                            Some(index) => index,
                            None => {
                                variables.push(name);
                                variables.len() - 1
                            }
                        };
                        format.push('{');
                        format.push_str(&index.to_string());
                        format.push('}');
                    }
                    i = next;
                    continue;
                }
            }
            format.push(chars[i]);
            i += 1;
        }

        found.then(|| VariableText {
            original: s.to_string(),
            format,
            conditions,
            variables,
        })
    }

    /// `VariableText.CheckConditionsAndLoadArgs` (`VariableText.cs:74-95`):
    /// every `{?Name}`/`{?!Name}` condition must equal its required bool
    /// (a missing/non-bool lookup answers false) AND every `{Name}` variable
    /// must resolve non-null. The args land in `out` in variable order.
    fn check_conditions_and_load_args(
        &self,
        lookup: &dyn Fn(&str) -> Option<Substitution>,
        out: &mut Vec<String>,
    ) -> bool {
        for c in &self.conditions {
            let got = lookup(&c.name).and_then(|v| v.as_bool()).unwrap_or(false);
            if got != c.required_value {
                return false;
            }
        }
        for v in &self.variables {
            match lookup(v) {
                Some(value) => out.push(value.display()),
                None => return false,
            }
        }
        true
    }

    /// `VariableText.ConditionsMet` (`VariableText.cs:97-100`): the same
    /// check `TryFormat` runs — conditions AND non-null variables.
    pub(super) fn conditions_met(&self, lookup: &dyn Fn(&str) -> Option<Substitution>) -> bool {
        let mut args = Vec::with_capacity(self.variables.len());
        self.check_conditions_and_load_args(lookup, &mut args)
    }

    /// `VariableText.TryFormat` (`VariableText.cs:102-113`): `None` when a
    /// condition or a variable is missing.
    pub(super) fn try_format(
        &self,
        lookup: &dyn Fn(&str) -> Option<Substitution>,
    ) -> Option<String> {
        let mut args = Vec::with_capacity(self.variables.len());
        if !self.check_conditions_and_load_args(lookup, &mut args) {
            return None;
        }
        Some(format_net(&self.format, &args))
    }
}

/// Matches `{(?!?)?([a-zA-Z][\w\.]*)}` at `chars[start] == '{'`. Returns the marker
/// (`""`, `"?"` or `"?!"`), the variable name and the index just past `}`.
/// A bare `!` is NOT a marker — `{!Name}` is plain text in the C# regex.
fn parse_substitution(chars: &[char], start: usize) -> Option<(&'static str, String, usize)> {
    let mut j = start + 1;
    let mut marker = "";
    if chars.get(j) == Some(&'?') {
        j += 1;
        marker = "?";
        if chars.get(j) == Some(&'!') {
            j += 1;
            marker = "?!";
        }
    }
    let name_start = j;
    while let Some(c) = chars.get(j) {
        // .NET `\w` in default (non-ECMAScript) mode is `L*`, `Mn`, `Nd`, `Pc`
        // (`VariableText.cs:29`), not Rust's `is_alphanumeric()` (`No`/`Nl`
        // included, `Mn`/`Pc` missing).
        if is_net_word_char(*c) || *c == '.' {
            j += 1;
        } else {
            break;
        }
    }
    let name: String = chars[name_start..j].iter().collect();
    if name.is_empty() || !chars[name_start].is_ascii_alphabetic() {
        return None;
    }
    if chars.get(j) != Some(&'}') {
        return None;
    }
    Some((marker, name, j + 1))
}

/// C# `string.Format` (`LocalizedText.cs:166-169`) with string arguments:
/// `{index[,alignment][:spec]}`, and the `{{` / `}}` escapes. A spec is either
/// the .NET standard numeric formatter the substitutions can reach (`D`, `F`,
/// `N`, `G`, `E`, `P`, `X`, invariant `.`/`,` separators — the default English
/// culture, while the C# uses the thread culture `LanguageManager.cs:97-98` sets)
/// or the custom positive;negative;zero grammar Terraria's tooltip rows use
/// (`{0:+0;-#}`, `CommonItemTooltip.PrefixArmorPenetration`/`PrefixTagDamage`).
/// Any other spec keeps the argument unchanged instead of throwing
/// `FormatException`.
///
/// Numeric rounding follows .NET Core 3.0+ (the Terraria 1.4.6.2 runtime:
/// `LanguageManager.cs:308` already uses the .NET Core-only
/// `string.Contains(char)` overload, while the `net40` in the decompiled
/// `.csproj` is a decompiler artifact): standard specifiers round the exact
/// binary value and break ties to even, so `2.675` prints "2.67" and `0.125`
/// prints "0.12"; the default `ToString()`/`G` is the shortest
/// round-trippable string (`FormatDouble` -> `Dragon4Double`, precision -1).
///
/// An out-of-range index keeps the original token instead of throwing
/// `FormatException`, so a malformed language file cannot crash the renderer.
pub fn format_net(format: &str, args: &[String]) -> String {
    // `string.Format(Value, args)` with `System.String` arguments
    // (`LocalizedText.cs:166-169`, `VariableText.cs:109`): a `System.String`
    // is not `IFormattable`, so a `:spec` on it is ignored.
    let args: Vec<FormatArg<'_>> = args.iter().map(|a| FormatArg::Text(a.as_str())).collect();
    format_net_args(format, &args).0
}

/// [`format_net`] with typed boxed arguments — the C# callers that pass an
/// `int`/`double` boxed object (`Language.GetTextValue(key, value)`): the
/// numeric standard/custom specifiers apply to them (`Int`/`Float` are
/// `IFormattable`; `Text`/`Bool` are not).
pub fn format_net_values(format: &str, args: &[Substitution]) -> String {
    let args: Vec<FormatArg<'_>> = args
        .iter()
        .map(|value| match value {
            Substitution::Bool(b) => FormatArg::Text(if *b { "True" } else { "False" }),
            Substitution::Int(i) => FormatArg::Int(*i),
            Substitution::Float(f) => FormatArg::Float(*f),
            Substitution::Text(t) => FormatArg::Text(t.as_str()),
        })
        .collect();
    format_net_args(format, &args).0
}

/// Strict twin for `NetworkText.ToString()`'s `Mode.Formattable` arm
/// (`Localization/NetworkText.cs:140-145`): `string.Format` throws
/// `FormatException` on an out-of-range index or malformed placeholder, the
/// catch calls `SetToEmptyLiteral()` (`:171-176`), so the resolved text is
/// `""`. The substitutions are `NetworkText[]` (`:17`, `:29-42`) and class
/// `NetworkText` implements no `IFormattable`, so `string.Format` ignores the
/// `:spec` part and calls `ToString()` (alignment still pads). Returns `None`
/// when `format_net` would have kept a malformed token.
pub fn format_net_strict(format: &str, args: &[String]) -> Option<String> {
    let args: Vec<FormatArg<'_>> = args.iter().map(|a| FormatArg::Text(a.as_str())).collect();
    let (out, malformed) = format_net_args(format, &args);
    if malformed { None } else { Some(out) }
}

use super::GameCulture as FmtCulture;

thread_local! {
    /// `Thread.CurrentThread.CurrentCulture`: `LanguageManager.SetLanguage`
    /// sets it from the selected `GameCulture` (`LanguageManager.cs:97-98`).
    static ACTIVE_CULTURE: std::cell::Cell<FmtCulture> =
        const { std::cell::Cell::new(FmtCulture::DEFAULT) };
}

/// Mirrors `Thread.CurrentThread.CurrentCulture = culture.CultureInfo`
/// (`LanguageManager.cs:97-98`); called by `LanguageManager::load_language`.
pub(super) fn set_active_culture(culture: FmtCulture) {
    ACTIVE_CULTURE.with(|c| c.set(culture));
}

/// The culture `string.Format`/`AppendFormat` format with on this thread.
fn active_culture() -> FmtCulture {
    ACTIVE_CULTURE.with(|c| c.get())
}

/// `NumberFormatInfo.NumberGroupSeparator` of the shipped cultures.
fn group_separator(culture: FmtCulture) -> char {
    match culture {
        FmtCulture::German
        | FmtCulture::Italian
        | FmtCulture::Spanish
        | FmtCulture::Portuguese => '.',
        FmtCulture::French => '\u{202F}',
        FmtCulture::Russian | FmtCulture::Polish => '\u{00A0}',
        _ => ',',
    }
}

/// `NumberFormatInfo.NumberDecimalSeparator`.
fn decimal_separator(culture: FmtCulture) -> char {
    crate::generation_progress::decimal_separator(culture)
}

/// One boxed `string.Format` argument (`VariableText.cs:92` stores `object`s).
/// `Text`/`Bool` are not `IFormattable` (a `:spec` is ignored); `Int`/`Float`
/// format with the specifier.
enum FormatArg<'a> {
    Text(&'a str),
    Int(i64),
    Float(f64),
}

impl FormatArg<'_> {
    fn render(&self) -> String {
        match *self {
            FormatArg::Text(t) => t.to_string(),
            FormatArg::Int(i) => i.to_string(),
            FormatArg::Float(f) => format_net_double(f),
        }
    }

    fn render_spec(&self, spec: &str) -> String {
        if spec.is_empty() {
            return self.render();
        }
        match *self {
            // `string.Format("{0:N0}", "1234")` returns "1234": a
            // `System.String` does not implement `IFormattable`.
            FormatArg::Text(_) => self.render(),
            FormatArg::Int(i) => apply_int_format(i, spec, active_culture()),
            FormatArg::Float(f) => apply_float_format(f, spec, active_culture()),
        }
    }
}

fn format_net_args(format: &str, args: &[FormatArg<'_>]) -> (String, bool) {
    let chars: Vec<char> = format.chars().collect();
    let mut out = String::with_capacity(format.len());
    let mut malformed = false;
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '{' if chars.get(i + 1) == Some(&'{') => {
                out.push('{');
                i += 2;
            }
            '{' => {
                let mut j = i + 1;
                let mut digits = String::new();
                while let Some(c) = chars.get(j) {
                    if c.is_ascii_digit() {
                        digits.push(*c);
                        j += 1;
                    } else {
                        break;
                    }
                }
                if digits.is_empty() {
                    malformed = true;
                    out.push('{');
                    i += 1;
                    continue;
                }
                // Collect an optional alignment and the format specifier:
                // `{index[,alignment][:format]}`. A positive width right-aligns
                // (space padding before), a negative one left-aligns. .NET
                // ignores whitespace around the index/alignment tokens
                // (`string.Format("{0 ,5}", 42)` = "   42").
                let skip_ws = |j: &mut usize| {
                    while matches!(chars.get(*j), Some(c) if c.is_ascii_whitespace()) {
                        *j += 1;
                    }
                };
                let mut alignment: Option<isize> = None;
                skip_ws(&mut j);
                if chars.get(j) == Some(&',') {
                    let mut k = j + 1;
                    skip_ws(&mut k);
                    let mut negative = false;
                    if chars.get(k) == Some(&'-') {
                        negative = true;
                        k += 1;
                        skip_ws(&mut k);
                    }
                    let mut width = String::new();
                    while let Some(c) = chars.get(k) {
                        if c.is_ascii_digit() {
                            width.push(*c);
                            k += 1;
                        } else {
                            break;
                        }
                    }
                    if !width.is_empty() {
                        if let Ok(w) = width.parse::<isize>() {
                            alignment = Some(if negative { -w } else { w });
                        }
                        j = k;
                    }
                }
                skip_ws(&mut j);
                let mut spec_start = j;
                if chars.get(j) == Some(&':') {
                    j += 1;
                    spec_start = j;
                }
                while let Some(c) = chars.get(j) {
                    if *c == '}' {
                        break;
                    }
                    j += 1;
                }
                if chars.get(j) != Some(&'}') {
                    malformed = true;
                    out.push('{');
                    i += 1;
                    continue;
                }
                let spec: String = chars[spec_start..j].iter().collect();
                match digits.parse::<usize>().ok().and_then(|n| args.get(n)) {
                    Some(a) => {
                        let rendered = a.render_spec(&spec);
                        let width = alignment.map(isize::unsigned_abs).unwrap_or(0);
                        // `string.Format` pads by `string.Length`, i.e. UTF-16
                        // code units (`LocalizedText.cs:166-169`): a non-BMP
                        // character counts as two.
                        let pad = width.saturating_sub(rendered.encode_utf16().count());
                        if alignment.is_some_and(|w| w > 0) {
                            out.extend(std::iter::repeat(' ').take(pad));
                            out.push_str(&rendered);
                        } else {
                            out.push_str(&rendered);
                            out.extend(std::iter::repeat(' ').take(pad));
                        }
                    }
                    None => {
                        malformed = true;
                        out.extend(chars[i..=j].iter());
                    }
                }
                i = j + 1;
            }
            '}' if chars.get(i + 1) == Some(&'}') => {
                out.push('}');
                i += 2;
            }
            '}' => {
                // A lone `}` throws FormatException in `string.Format`.
                malformed = true;
                out.push('}');
                i += 1;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    (out, malformed)
}

/// .NET Core `double.ToString()`: the shortest round-trippable decimal
/// (`Number.Formatting.cs` `FormatDouble` -> `Dragon4Double` with precision
/// -1), printed by the general rule under the active thread culture
/// (`.NET Core 3.0+` uses ICU symbols: `∞`/`-∞`, localized `NaN`).
pub(super) fn format_net_double(value: f64) -> String {
    format_net_general_shortest(value, active_culture())
}

/// [`format_net_double`] under the invariant culture: the JSON loader's
/// `Convert.ChangeType(..., CultureInfo.InvariantCulture)` (`json.rs:31`).
pub(super) fn format_net_double_invariant(value: f64) -> String {
    format_net_general_shortest(value, FmtCulture::DEFAULT)
}

/// The `NumberFormatInfo` special-double symbols (`NaN`, `∞`, `-∞`) of
/// `culture`; `None` for finite values.
fn format_net_special(value: f64, culture: FmtCulture) -> Option<String> {
    if value.is_nan() {
        Some(match culture {
            FmtCulture::Russian => "не\u{00A0}число".to_string(),
            FmtCulture::ChineseTraditional => "非數值".to_string(),
            _ => "NaN".to_string(),
        })
    } else if value == f64::INFINITY {
        Some("\u{221E}".to_string())
    } else if value == f64::NEG_INFINITY {
        Some("-\u{221E}".to_string())
    } else {
        None
    }
}

/// `double.ToString()` / `double.ToString("G")` / `"G0"` on .NET Core 3.0+:
/// shortest round-trippable digits (`FormatDouble` precision -1). The
/// scientific switch uses `nMaxDigits = Math.Max(number.DigitsCount, 17)`
/// (`DoublePrecision`), so `1e15` stays fixed while a 17-digit value with
/// scale 18 switches to `E`.
fn format_net_general_shortest(value: f64, culture: FmtCulture) -> String {
    if let Some(special) = format_net_special(value, culture) {
        return special;
    }
    let negative = value.is_sign_negative();
    if value == 0.0 {
        // .NET Core keeps the sign of -0.0 (`(-0.0).ToString()` is "-0").
        return if negative { "-0".to_string() } else { "0".to_string() };
    }
    let (digits, exponent) = shortest_decimal_parts(value.abs());
    let max_digits = digits.len().max(17);
    format_net_general_parts(negative, &digits, exponent, max_digits, culture)
}

/// Split Rust's shortest scientific form (`{:e}`, one leading digit, no
/// trailing zeros) into `(digits, exponent)`, with
/// `value == 0.digits * 10^(exponent + 1)`.
fn shortest_decimal_parts(abs: f64) -> (String, i32) {
    let sci = format!("{:e}", abs);
    let (mantissa, exponent) = sci.split_once('e').unwrap_or((sci.as_str(), "0"));
    let digits: String = mantissa.chars().filter(|c| c.is_ascii_digit()).collect();
    let digits = digits.trim_end_matches('0');
    let digits = if digits.is_empty() { "0" } else { digits };
    (digits.to_string(), exponent.parse().unwrap_or(0))
}

/// `value.ToString("G<precision>")` on .NET Core 3.0+ (`precision >= 1`):
/// the exact binary value rounded to `precision` significant digits
/// (`Dragon4Double` with `isSignificantDigits` true), trailing zeros
/// dropped, then the general fixed/scientific rule with
/// `max_digits = precision`. Precision is capped at 99 like .NET Core 3.x
/// (Terraria only uses small values and `G0`).
fn format_net_general(value: f64, precision: usize, culture: FmtCulture) -> String {
    if let Some(special) = format_net_special(value, culture) {
        return special;
    }
    let negative = value.is_sign_negative();
    if value == 0.0 {
        return if negative { "-0".to_string() } else { "0".to_string() };
    }
    let precision = precision.clamp(1, 99);
    // Rust's `{:.*e}` rounds the exact binary value ties-to-even, the same
    // rule as Dragon4.
    let sci = format!("{:.*e}", precision - 1, value.abs());
    let (mantissa, exponent) = sci.split_once('e').unwrap_or((sci.as_str(), "0"));
    let digits: String = mantissa.chars().filter(|c| c.is_ascii_digit()).collect();
    let digits = digits.trim_end_matches('0');
    let digits = if digits.is_empty() { "0" } else { digits };
    let exponent: i32 = exponent.parse().unwrap_or(0);
    format_net_general_parts(negative, digits, exponent, precision, culture)
}

/// `Number.Formatting.cs` `FormatGeneral` (`:3704-3750`): print `digits`
/// with the decimal point after `scale = exponent + 1` digits; scientific
/// (`E±dd`, at least two exponent digits) outside `-3..=max_digits`.
fn format_net_general_parts(
    negative: bool,
    digits: &str,
    exponent: i32,
    max_digits: usize,
    culture: FmtCulture,
) -> String {
    let scale = exponent + 1;
    let scientific = scale > max_digits as i32 || scale < -3;
    let mut out = String::new();
    if negative {
        out.push('-');
    }
    if scientific {
        out.push_str(&digits[..1]);
        if digits.len() > 1 {
            out.push(decimal_separator(culture));
            out.push_str(&digits[1..]);
        }
        out.push('E');
        out.push(if exponent < 0 { '-' } else { '+' });
        let magnitude = exponent.unsigned_abs();
        if magnitude < 10 {
            out.push('0');
        }
        out.push_str(&magnitude.to_string());
    } else if scale <= 0 {
        out.push('0');
        out.push(decimal_separator(culture));
        for _ in 0..(-scale) {
            out.push('0');
        }
        out.push_str(digits);
    } else {
        let int_len = scale as usize;
        if digits.len() <= int_len {
            out.push_str(digits);
            for _ in digits.len()..int_len {
                out.push('0');
            }
        } else {
            out.push_str(&digits[..int_len]);
            out.push(decimal_separator(culture));
            out.push_str(&digits[int_len..]);
        }
    }
    out
}

/// Split a leading `-` off a rendered numeric argument.
fn split_sign(arg: &str) -> (bool, &str) {
    match arg.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, arg),
    }
}

/// `NumberGroupSeparator` of `culture` before every third integer digit.
fn group_digits(digits: &str, separator: char) -> String {
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(separator);
        }
        out.push(c);
    }
    out
}

/// A non-negative finite value with exactly `precision` decimals (the `F`/`N`
/// body). .NET Core 3.0+ rounds the exact binary value and breaks exact ties
/// to even (`Number.Formatting.cs` `Dragon4Double` / `RoundNumber`), so
/// `2.675` prints "2.67" and `0.125` prints "0.12"; Rust's `{:.*}` uses the
/// same exact conversion and ties-to-even rule.
fn format_fixed_magnitude(
    value: f64,
    precision: usize,
    group: bool,
    culture: FmtCulture,
) -> String {
    if let Some(special) = format_net_special(value, culture) {
        return special;
    }
    let rendered = format!("{:.*}", precision, value);
    let (int_digits, frac_digits) = match rendered.split_once('.') {
        Some((int_digits, frac_digits)) => (int_digits, frac_digits),
        None => (rendered.as_str(), ""),
    };
    let mut out = String::new();
    if group {
        out.push_str(&group_digits(int_digits, group_separator(culture)));
    } else {
        out.push_str(int_digits);
    }
    if precision > 0 {
        out.push(decimal_separator(culture));
        out.push_str(frac_digits);
    }
    out
}

/// `value.ToString("N<precision>")` / `"F<precision>"` on a rounded argument.
fn format_net_number(
    arg: &str,
    precision: usize,
    group: bool,
    culture: FmtCulture,
) -> Option<String> {
    let (negative, body) = split_sign(arg);
    if let Ok(int) = body.parse::<u64>() {
        let digits = int.to_string();
        let mut out = String::with_capacity(digits.len() + precision + 1);
        if negative {
            out.push('-');
        }
        if group {
            out.push_str(&group_digits(&digits, group_separator(culture)));
        } else {
            out.push_str(&digits);
        }
        if precision > 0 {
            out.push(decimal_separator(culture));
            for _ in 0..precision {
                out.push('0');
            }
        }
        return Some(out);
    }
    let value: f64 = body.parse().ok()?;
    if let Some(special) = format_net_special(value, culture) {
        return Some(if negative && !value.is_nan() {
            format!("-{special}")
        } else {
            special
        });
    }
    let mut out = String::new();
    if negative {
        out.push('-');
    }
    out.push_str(&format_fixed_magnitude(value, precision, group, culture));
    Some(out)
}

/// [`format_net_number`] for a boxed `double` argument.
fn format_net_number_f64(value: f64, precision: usize, group: bool, culture: FmtCulture) -> String {
    if let Some(special) = format_net_special(value, culture) {
        return if value.is_sign_negative() && !value.is_nan() {
            format!("-{special}")
        } else {
            special
        };
    }
    let negative = value.is_sign_negative();
    let magnitude = format_fixed_magnitude(value.abs(), precision, group, culture);
    if negative {
        format!("-{magnitude}")
    } else {
        magnitude
    }
}

/// `value.ToString("D<precision>")`: minimum digit count, sign outside the pad.
fn format_decimal_int(value: i64, precision: usize) -> String {
    let digits = value.unsigned_abs().to_string();
    let width = precision.max(digits.len());
    let mut out = String::with_capacity(width + 1);
    if value < 0 {
        out.push('-');
    }
    for _ in digits.len()..width {
        out.push('0');
    }
    out.push_str(&digits);
    out
}

/// `value.ToString("X<precision>")`: two's-complement hex. The C# localized
/// arguments are boxed `System.Int32` (`Lang.cs:123-124` counters,
/// `Main.cs:21558` prefix stats), whose `"X"` is 32-bit (`(-1).ToString("X")`
/// is `"FFFFFFFF"`); values outside the Int32 range keep 64-bit width.
fn format_hex(value: i64, precision: usize, upper: bool) -> String {
    let digits = match i32::try_from(value) {
        Ok(v) if upper => format!("{:X}", v as u32),
        Ok(v) => format!("{:x}", v as u32),
        Err(_) if upper => format!("{:X}", value as u64),
        Err(_) => format!("{:x}", value as u64),
    };
    let width = precision.max(digits.len());
    let mut out = String::with_capacity(width);
    for _ in digits.len()..width {
        out.push('0');
    }
    out.push_str(&digits);
    out
}

/// `value.ToString("E<precision>")`: `precision` fraction digits and the
/// .NET exponent form (sign plus at least three digits).
fn format_exponential(
    value: f64,
    precision: usize,
    upper: bool,
    culture: FmtCulture,
) -> String {
    if let Some(special) = format_net_special(value, culture) {
        return special;
    }
    let sci = format!("{:.*e}", precision, value.abs());
    let (mantissa, exponent) = sci.split_once('e').unwrap_or((sci.as_str(), "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let mut out = String::new();
    if value.is_sign_negative() {
        out.push('-');
    }
    for c in mantissa.chars() {
        out.push(if c == '.' { decimal_separator(culture) } else { c });
    }
    out.push(if upper { 'E' } else { 'e' });
    out.push(if exponent < 0 { '-' } else { '+' });
    let magnitude = exponent.unsigned_abs();
    if magnitude < 100 {
        out.push('0');
    }
    if magnitude < 10 {
        out.push('0');
    }
    out.push_str(&magnitude.to_string());
    out
}

/// Wrap a percent magnitude in the culture's `PercentPositivePattern`
/// (`culture.rs::percent_positive_pattern`: 0 = `"n %"`, 1 = `"n%"`).
fn percent_with(negative: bool, magnitude: &str, culture: FmtCulture) -> String {
    let sign = if negative { "-" } else { "" };
    if culture.percent_positive_pattern() == 0 {
        format!("{sign}{magnitude} %")
    } else {
        format!("{sign}{magnitude}%")
    }
}

/// `value.ToString("P<precision>")`: percent scale, grouped `N` body, `%`
/// placed by the culture's `PercentPositivePattern`.
fn format_net_percent(arg: &str, precision: usize, culture: FmtCulture) -> Option<String> {
    let (negative, body) = split_sign(arg);
    if let Ok(int) = body.parse::<u64>() {
        // Integral arguments scale exactly (like .NET's Int64 `P`:
        // `long.MaxValue.ToString("P0")` has no double rounding).
        let digits = (u128::from(int) * 100).to_string();
        let mut magnitude = String::new();
        magnitude.push_str(&group_digits(&digits, group_separator(culture)));
        if precision > 0 {
            magnitude.push(decimal_separator(culture));
            for _ in 0..precision {
                magnitude.push('0');
            }
        }
        return Some(percent_with(negative, &magnitude, culture));
    }
    let value: f64 = body.parse().ok()?;
    if let Some(special) = format_net_special(value, culture) {
        return Some(if negative && !value.is_nan() {
            format!("-{special}")
        } else {
            special
        });
    }
    let magnitude = format_percent_magnitude(value, precision, culture);
    Some(percent_with(negative, &magnitude, culture))
}

/// [`format_net_percent`] for a boxed `double` argument.
fn format_net_percent_f64(value: f64, precision: usize, culture: FmtCulture) -> String {
    if let Some(special) = format_net_special(value, culture) {
        return if value.is_sign_negative() && !value.is_nan() {
            format!("-{special}")
        } else {
            special
        };
    }
    let negative = value.is_sign_negative();
    let magnitude = format_percent_magnitude(value.abs(), precision, culture);
    percent_with(negative, &magnitude, culture)
}

/// `value.ToString("P<precision>")`'s floating-point body: `NumberToString`
/// (`Number.Formatting.cs:3003-3018`) shifts `number.Scale` by 2 — a decimal
/// shift of the exact binary digits, NOT a binary `* 100.0` — then rounds to
/// `precision` decimals. Formatting `value` to `precision + 2` decimals with
/// Rust's exact converter and moving the point two digits right is that same
/// single rounding step (no double rounding, no multiply error).
fn format_percent_magnitude(value: f64, precision: usize, culture: FmtCulture) -> String {
    let rendered = format!("{:.*}", precision + 2, value);
    let (int_digits, frac_digits) = match rendered.split_once('.') {
        Some((int_digits, frac_digits)) => (int_digits, frac_digits),
        None => (rendered.as_str(), "00"),
    };
    let mut shifted = String::with_capacity(int_digits.len() + 2);
    shifted.push_str(int_digits);
    shifted.push_str(&frac_digits[..2]);
    // `0.001` at P0 renders "0.00" + "1..." -> shift "000": normalise.
    let trimmed = shifted.trim_start_matches('0');
    let int_part = if trimmed.is_empty() { "0" } else { trimmed };
    let mut out = String::new();
    out.push_str(&group_digits(int_part, group_separator(culture)));
    if precision > 0 {
        out.push(decimal_separator(culture));
        out.push_str(&frac_digits[2..]);
    }
    out
}

/// A single-section standard specifier shape (`[DdFfNnGgEePpXx][precision]`):
/// one ASCII letter optionally followed by digits.
fn standard_shape(spec: &str) -> Option<(char, &str)> {
    let code = spec.chars().next()?;
    let rest = &spec[code.len_utf8()..];
    if code.is_ascii_alphabetic() && rest.bytes().all(|b| b.is_ascii_digit()) {
        Some((code, rest))
    } else {
        None
    }
}

fn spec_precision(rest: &str) -> Option<Option<usize>> {
    if rest.is_empty() {
        Some(None)
    } else {
        rest.parse::<usize>().ok().map(Some)
    }
}

/// `value.ToString("G<precision>")` on an integral argument: `G`/`G0` keeps
/// the exact decimal digits (`long.MaxValue.ToString("G")` =
/// `"9223372036854775807"`, never the f64 `9.223372036854776E+18`); `G<n>`
/// keeps the exact digits when they fit `n` significant digits
/// (`9007199254740993.ToString("G17")`) and otherwise rounds to `n` of them.
fn format_net_general_int(value: i64, precision: Option<usize>) -> String {
    let digits = value.unsigned_abs().to_string();
    let p = match precision {
        None | Some(0) => return value.to_string(),
        Some(p) => p.clamp(1, 99),
    };
    if digits.len() <= p {
        return value.to_string();
    }
    format_net_general(value as f64, p, active_culture())
}

/// One .NET standard numeric specifier (`[DdFfNnGgEePpXx][precision]`) on a
/// boxed `Int64`. `None` when the specifier does not fit the value.
fn apply_int_standard_spec(
    value: i64,
    code: char,
    precision: Option<usize>,
    culture: FmtCulture,
) -> Option<String> {
    match code {
        'D' | 'd' => Some(format_decimal_int(value, precision.unwrap_or(0))),
        'X' => Some(format_hex(value, precision.unwrap_or(0), true)),
        'x' => Some(format_hex(value, precision.unwrap_or(0), false)),
        'N' | 'n' => format_net_number(&value.to_string(), precision.unwrap_or(2), true, culture),
        'F' | 'f' => format_net_number(&value.to_string(), precision.unwrap_or(2), false, culture),
        'E' | 'e' => Some(format_exponential(
            value as f64,
            precision.unwrap_or(6),
            code.is_ascii_uppercase(),
            culture,
        )),
        'G' | 'g' => Some(format_net_general_int(value, precision)),
        'P' | 'p' => format_net_percent(&value.to_string(), precision.unwrap_or(2), culture),
        _ => None,
    }
}

/// One .NET standard numeric specifier on a boxed `double`. `D`/`X` do not
/// fit a double (C# throws `FormatException`); the port keeps the rendered
/// argument. Fractional `G`/`G0` is the shortest round-trippable string and
/// `G<n>` keeps `n` significant digits.
fn apply_float_standard_spec(
    value: f64,
    code: char,
    precision: Option<usize>,
    culture: FmtCulture,
) -> Option<String> {
    match code {
        'D' | 'd' | 'X' | 'x' => None,
        'N' | 'n' => Some(format_net_number_f64(
            value,
            precision.unwrap_or(2),
            true,
            culture,
        )),
        'F' | 'f' => Some(format_net_number_f64(
            value,
            precision.unwrap_or(2),
            false,
            culture,
        )),
        'E' | 'e' => Some(format_exponential(
            value,
            precision.unwrap_or(6),
            code.is_ascii_uppercase(),
            culture,
        )),
        'G' | 'g' => Some(match precision {
            Some(0) | None => format_net_general_shortest(value, culture),
            Some(p) => format_net_general(value, p, culture),
        }),
        'P' | 'p' => Some(format_net_percent_f64(
            value,
            precision.unwrap_or(2),
            culture,
        )),
        _ => None,
    }
}

/// One token of a .NET custom numeric format section after unescaping (`\c`
/// and `'...'`/`"..."` are literals).
#[derive(Clone, Copy)]
enum CustomToken {
    Hole(char),
    Dot,
    Comma,
    Literal(char),
    Percent(char),
}

/// The numeric argument of a custom format section (non-negative magnitude).
#[derive(Clone, Copy)]
enum CustomMagnitude {
    Int(u64),
    Float(f64),
}

/// Split a custom numeric format section into tokens (`\c` and `'...'` /
/// `"..."` literals lose their delimiters, `.NET` `(5).ToString("\"x\"0")` =
/// "x5").
fn tokenize_custom_section(section: &str) -> Vec<CustomToken> {
    let raw: Vec<char> = section.chars().collect();
    let mut tokens = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        match raw[i] {
            '\\' => {
                i += 1;
                if let Some(&c) = raw.get(i) {
                    tokens.push(CustomToken::Literal(c));
                }
            }
            quote @ ('\'' | '"') => {
                i += 1;
                while i < raw.len() && raw[i] != quote {
                    tokens.push(CustomToken::Literal(raw[i]));
                    i += 1;
                }
            }
            '0' | '#' => tokens.push(CustomToken::Hole(raw[i])),
            '.' => tokens.push(CustomToken::Dot),
            ',' => tokens.push(CustomToken::Comma),
            c @ ('%' | '\u{2030}') => tokens.push(CustomToken::Percent(c)),
            c => tokens.push(CustomToken::Literal(c)),
        }
        i += 1;
    }
    tokens
}

/// Render one section of the .NET custom numeric grammar for a non-negative
/// magnitude: integer `0`/`#` holes fill right-to-left (overflow before the
/// leftmost hole), fractional holes fill left-to-right from the fraction
/// rounded ties-to-even to the hole count (`(5).ToString("0.0")` = "5.0",
/// `(12.345).ToString("0.0")` = "12.3", `(5).ToString("#.##")` = "5"), `,` is
/// the group placeholder, `%`/`‰` scale by 100/1000. `sign` is the leading `-`
/// for a single-section spec (a negative section carries its own).
fn render_custom_section(
    section: &str,
    magnitude: CustomMagnitude,
    sign: &str,
    culture: FmtCulture,
) -> String {
    let tokens = tokenize_custom_section(section);
    let decimal_at = tokens.iter().position(|t| matches!(t, CustomToken::Dot));
    let (int_tokens, frac_tokens) = match decimal_at {
        Some(d) => (&tokens[..d], &tokens[d + 1..]),
        None => (&tokens[..], &tokens[0..0]),
    };
    let scale_exp: u32 = tokens
        .iter()
        .map(|t| match t {
            CustomToken::Percent('%') => 2,
            CustomToken::Percent(_) => 3,
            _ => 0,
        })
        .sum();
    let frac_len = frac_tokens
        .iter()
        .filter(|t| matches!(t, CustomToken::Hole(_)))
        .count();
    let (int_digits, frac_digits) = match magnitude {
        CustomMagnitude::Int(value) => (
            (u128::from(value) * 10u128.pow(scale_exp)).to_string(),
            String::new(),
        ),
        CustomMagnitude::Float(value) => {
            // Like `P` (`format_percent_magnitude`), a `%`/`‰` shift moves the
            // exact decimal point in one rounding step (no binary multiply).
            let scaled = format!("{:.*}", frac_len + scale_exp as usize, value);
            let (whole, frac) = match scaled.split_once('.') {
                Some((whole, frac)) => (whole, frac),
                None => (scaled.as_str(), ""),
            };
            let mut combined = String::with_capacity(whole.len() + scale_exp as usize);
            combined.push_str(whole);
            combined.push_str(&frac[..scale_exp as usize]);
            let trimmed = combined.trim_start_matches('0');
            let whole = if trimmed.is_empty() { "0" } else { trimmed };
            (
                whole.to_string(),
                frac[scale_exp as usize..].to_string(),
            )
        }
    };
    // .NET's custom formatter has no significant digits for zero, so no '#'
    // hole is filled: `(0).ToString("##")` is "", not "0" (a '0' hole still
    // pads below).
    let int_digits = if int_digits == "0" {
        ""
    } else {
        int_digits.as_str()
    };
    let int_holes: Vec<usize> = int_tokens
        .iter()
        .enumerate()
        .filter(|(_, t)| matches!(t, CustomToken::Hole(_)))
        .map(|(i, _)| i)
        .collect();
    // A ',' between integer digit holes is the group-separator placeholder,
    // not a literal: `(1234).ToString("#,#")` is "1,234".
    let is_group_marker = |i: usize| {
        matches!(int_tokens[i], CustomToken::Comma) && int_holes.iter().any(|h| *h > i)
    };
    let grouping = (0..int_tokens.len()).any(is_group_marker);
    let mut fill: Vec<Option<char>> = vec![None; int_holes.len()];
    let mut di = int_digits.len();
    for k in (0..int_holes.len()).rev() {
        if di > 0 {
            di -= 1;
            fill[k] = Some(int_digits.as_bytes()[di] as char);
        } else if matches!(int_tokens[int_holes[k]], CustomToken::Hole('0')) {
            fill[k] = Some('0');
        }
    }
    let overflow = &int_digits[..di];
    let mut rendered = String::new();
    // With grouping the integer digits are collected separately so the
    // separators land inside the whole integer run (overflow plus holes).
    let mut integer_digits = String::new();
    let mut integer_at: Option<usize> = None;
    let mut k = 0usize;
    let mut overflow_done = false;
    if int_holes.is_empty() {
        if decimal_at.is_some() {
            rendered.push_str(int_digits);
        }
    }
    for (i, token) in int_tokens.iter().enumerate() {
        match token {
            CustomToken::Hole(_) => {
                if !overflow_done && i == int_holes[0] {
                    if grouping {
                        integer_at.get_or_insert(rendered.len());
                        integer_digits.push_str(overflow);
                    } else {
                        rendered.push_str(overflow);
                    }
                    overflow_done = true;
                }
                if let Some(d) = fill[k] {
                    if grouping {
                        integer_at.get_or_insert(rendered.len());
                        integer_digits.push(d);
                    } else {
                        rendered.push(d);
                    }
                }
                k += 1;
            }
            CustomToken::Comma if is_group_marker(i) => {}
            CustomToken::Comma => rendered.push(','),
            CustomToken::Dot => rendered.push(decimal_separator(culture)),
            CustomToken::Literal(c) | CustomToken::Percent(c) => rendered.push(*c),
        }
    }
    if let Some(at) = integer_at {
        rendered.insert_str(at, &group_digits(&integer_digits, group_separator(culture)));
    }
    if decimal_at.is_some() {
        let frac_holes: Vec<usize> = frac_tokens
            .iter()
            .enumerate()
            .filter(|(_, t)| matches!(t, CustomToken::Hole(_)))
            .map(|(i, _)| i)
            .collect();
        let frac_fill: Vec<char> = (0..frac_holes.len())
            .map(|j| {
                if j < frac_digits.len() {
                    frac_digits.as_bytes()[j] as char
                } else {
                    '0'
                }
            })
            .collect();
        // `#` is the optional-digit hole: trailing zeros are dropped
        // (`(5).ToString("#.##")` = "5", `(5).ToString("0.0")` = "5.0").
        let mut emit_holes = frac_holes.len();
        while emit_holes > 0 {
            let j = emit_holes - 1;
            if matches!(frac_tokens[frac_holes[j]], CustomToken::Hole('#'))
                && frac_fill[j] == '0'
            {
                emit_holes -= 1;
            } else {
                break;
            }
        }
        let mut frac_out = String::new();
        let mut j = 0usize;
        for token in frac_tokens {
            match token {
                CustomToken::Hole(_) => {
                    if j < emit_holes {
                        frac_out.push(frac_fill[j]);
                    }
                    j += 1;
                }
                CustomToken::Comma => frac_out.push(','),
                CustomToken::Dot => frac_out.push(decimal_separator(culture)),
                CustomToken::Literal(c) | CustomToken::Percent(c) => frac_out.push(*c),
            }
        }
        if frac_holes.is_empty() || emit_holes > 0 {
            rendered.push(decimal_separator(culture));
        }
        rendered.push_str(&frac_out);
    }
    format!("{sign}{rendered}")
}

/// Render a one/multi-section `;`-separated custom format spec for a boxed
/// value (`positive;negative;zero`; with a negative section the magnitude
/// prints without the sign, the section's literals carry it).
fn render_custom_format(
    spec: &str,
    is_negative: bool,
    is_zero: bool,
    magnitude: CustomMagnitude,
    culture: FmtCulture,
) -> String {
    let sections: Vec<&str> = spec.split(';').collect();
    let (section, sign) = if sections.len() >= 2 {
        if is_negative {
            (sections[1], "")
        } else if is_zero {
            // .NET: an empty third section behaves as if it were absent, so
            // zero reuses the positive section (`(0).ToString("a;b;;")` = "a").
            (
                sections
                    .get(2)
                    .filter(|s| !s.is_empty())
                    .copied()
                    .unwrap_or(sections[0]),
                "",
            )
        } else {
            (sections[0], "")
        }
    } else if is_negative {
        (sections[0], "-")
    } else {
        (sections[0], "")
    };
    render_custom_section(section, magnitude, sign, culture)
}

/// The `{0:spec}` formatter for a boxed `Int64` argument. A single-section
/// standard specifier is delegated to [`apply_int_standard_spec`]; everything
/// else is the custom grammar .NET's `string.Format` runs on the boxed
/// substitution (`VariableText.cs:109` / `LocalizedText.cs:166`), including
/// the tooltip's `{0:+0;-#}` rows (`CommonItemTooltip.PrefixArmorPenetration`
/// / `PrefixTagDamage`, `Main.cs:21559`/`:21566`). A literal-only spec renders
/// its literals (`(5).ToString("abc")` = "abc"); an unrecognised spec passes
/// the argument through unchanged (the port's defensive stand-in for C#'s
/// `FormatException`). Custom exponent specifiers (`E+0`/`e+0`) are not
/// implemented (documented in `docs/ANALYSIS.md`).
fn apply_int_format(value: i64, spec: &str, culture: FmtCulture) -> String {
    if spec.is_empty() {
        return value.to_string();
    }
    // Custom numeric format vs standard specifier (.NET's rule): a
    // multi-section spec is always custom; a single-section spec is standard
    // when it is one alphabetic char optionally followed by digits (N0, D5,
    // F2).
    if !spec.contains(';') {
        if let Some((code, rest)) = standard_shape(spec) {
            if let Some(precision) = spec_precision(rest) {
                return apply_int_standard_spec(value, code, precision, culture)
                    .unwrap_or_else(|| value.to_string());
            }
            return value.to_string();
        }
    }
    render_custom_format(
        spec,
        value < 0,
        value == 0,
        CustomMagnitude::Int(value.unsigned_abs()),
        culture,
    )
}

/// The `{0:spec}` formatter for a boxed `double` argument (`D`/`X` are not
/// valid double specifiers and leave the rendered argument).
fn apply_float_format(value: f64, spec: &str, culture: FmtCulture) -> String {
    let rendered = || format_net_double(value);
    if spec.is_empty() {
        return rendered();
    }
    if !spec.contains(';') {
        if let Some((code, rest)) = standard_shape(spec) {
            if let Some(precision) = spec_precision(rest) {
                return apply_float_standard_spec(value, code, precision, culture)
                    .unwrap_or_else(rendered);
            }
            return rendered();
        }
    }
    if let Some(special) = format_net_special(value, culture) {
        return special;
    }
    render_custom_format(
        spec,
        value < 0.0,
        value == 0.0,
        CustomMagnitude::Float(value.abs()),
        culture,
    )
}

#[cfg(test)]
mod w4_f28_tests {
    use super::format_net;

    /// W4-f28 — the `{0:+0;-#}` section format the prefix tooltip's armor
    /// penetration / tag damage rows use (`CommonItemTooltip
    /// .PrefixArmorPenetration`, `Main.cs:21141`/`:21148`): .NET's
    /// `(+5).ToString("+0;-#")` = "+5", `(-3)` = "-3", `(0)` = "+0"
    /// (the positive section renders zero when no third section exists).
    #[test]
    fn the_prefix_rows_section_format_matches_dotnet() {
        let f = "{0:+0;-#} armor penetration";
        assert_eq!(format_net(f, &["5".into()]), "+5 armor penetration");
        assert_eq!(format_net(f, &["-3".into()]), "-3 armor penetration");
        assert_eq!(format_net(f, &["0".into()]), "+0 armor penetration");
        assert_eq!(format_net(f, &["12".into()]), "+12 armor penetration");
        assert_eq!(format_net(f, &["-12".into()]), "-12 armor penetration");
    }

    /// The plain holes keep their behaviour — the spec-less rows and the
    /// two-argument `RestoresLifeRange` (`Main.cs:20881`).
    #[test]
    fn plain_and_two_arg_holes_still_format() {
        assert_eq!(
            format_net("Restores from {0} to {1} life", &["50".into(), "120".into()]),
            "Restores from 50 to 120 life"
        );
        assert_eq!(format_net("{{0}}", &[]), "{0}");
        // Out-of-range keeps the token (the no-FormatException rule).
        assert_eq!(format_net("{1}", &["a".into()]), "{1}");
        // A non-numeric argument passes through even with a numeric spec.
        assert_eq!(format_net("{0:+0;-#}", &["x".into()]), "x");
        // A standard (non-section) specifier is honoured, not ignored: .NET
        // `AppendFormat` renders a numeric argument with its standard
        // specifier (`LocalizedText.cs:166-169`, `VariableText.cs:109`), so
        // `N0` groups `1234` as "1,234" (C# `Substitution`/`apply_standard_spec`).
        assert_eq!(format_net("{0:N0}", &["1234".into()]), "1,234");
    }

    /// The zero-padding and optional-digit holes of the custom grammar
    /// (`000` pads, `##` drops) — exercised so the fill loop cannot drift.
    #[test]
    fn zero_pad_and_optional_holes() {
        assert_eq!(format_net("{0:000}", &["7".into()]), "007");
        assert_eq!(format_net("{0:000}", &["-7".into()]), "-007");
        assert_eq!(format_net("{0:##}", &["7".into()]), "7");
        assert_eq!(format_net("{0:+0;-#;zero}", &["0".into()]), "zero");
        // Digits left of the leftmost hole prepend (.NET overflow rule).
        assert_eq!(format_net("{0:0}", &["123".into()]), "123");
        assert_eq!(format_net("{0:+0;-#}", &["-12".into()]), "-12");
    }

    /// .NET's custom formatter has no significant digits for zero, so `#` holes
    /// stay empty (`(0).ToString("##")` = "") while `0` holes still pad.
    #[test]
    fn zero_fills_no_optional_hole() {
        assert_eq!(format_net("{0:##}", &["0".into()]), "");
        assert_eq!(format_net("{0:#,#}", &["0".into()]), "");
        assert_eq!(format_net("{0:#,##0}", &["0".into()]), "0");
        assert_eq!(format_net("{0:000}", &["0".into()]), "000");
    }

    /// A `,` between integer digit holes is the group separator
    /// (`(1234).ToString("#,#")` = "1,234"), not a literal.
    #[test]
    fn comma_groups_the_integer_digits() {
        assert_eq!(format_net("{0:#,#}", &["1234".into()]), "1,234");
        assert_eq!(format_net("{0:#,##0}", &["1234".into()]), "1,234");
        assert_eq!(format_net("{0:#,##0}", &["5".into()]), "5");
    }

    /// A literal-only spec renders its literals, and an empty trailing section
    /// behaves as if absent (`(0).ToString("a;b;;")` = "a").
    #[test]
    fn literal_only_and_empty_sections_follow_dotnet() {
        assert_eq!(format_net("{0:a;b;}", &["0".into()]), "a");
        assert_eq!(format_net("{0:+0;-#;}", &["0".into()]), "+0");
        assert_eq!(format_net("{0:+0;-#;}", &["5".into()]), "+5");
        assert_eq!(format_net("{0:+0;-#;}", &["-5".into()]), "-5");
    }

    /// `G`/`G0` on an integral substitution keeps the exact Int64 digits
    /// (`long.MaxValue.ToString("G")` = "9223372036854775807"), not the f64
    /// 9.223372036854776E+18; `G<n>` still goes through the double path.
    #[test]
    fn general_g0_keeps_exact_integer_digits() {
        use super::{format_net_values, Substitution};
        assert_eq!(
            format_net_values("{0:G}", &[Substitution::Int(9223372036854775807)]),
            "9223372036854775807"
        );
        assert_eq!(
            format_net_values("{0:G0}", &[Substitution::Int(9223372036854775807)]),
            "9223372036854775807"
        );
        assert_eq!(
            format_net_values("{0:G}", &[Substitution::Int(123456789012345678)]),
            "123456789012345678"
        );
    }

    /// The custom numeric grammar treats `.` as the decimal position and
    /// formats floating substitutions: `(5).ToString("0.0")` = "5.0",
    /// `(12.345).ToString("0.0")` = "12.3", `(5).ToString("#.##")` = "5",
    /// `(1234).ToString("0.00")` = "1234.00"; `%` scales by 100 and quoted
    /// literals lose their delimiters; whitespace around an alignment is
    /// ignored (`string.Format("{0 ,5}", 42)` = "   42").
    #[test]
    fn custom_numeric_specs_honour_the_decimal_point_and_floats() {
        use super::{format_net_values, Substitution};
        let i = |v: i64| Substitution::Int(v);
        let f = |v: f64| Substitution::Float(v);
        assert_eq!(format_net_values("{0:0.0}", &[i(5)]), "5.0");
        assert_eq!(format_net_values("{0:0.0}", &[i(42)]), "42.0");
        assert_eq!(format_net_values("{0:0.00}", &[i(5)]), "5.00");
        assert_eq!(format_net_values("{0:00.00}", &[i(5)]), "05.00");
        assert_eq!(format_net_values("{0:0.00}", &[i(1234)]), "1234.00");
        assert_eq!(format_net_values("{0:#.##}", &[i(5)]), "5");
        assert_eq!(format_net_values("{0:0.0}", &[f(12.345)]), "12.3");
        assert_eq!(format_net_values("{0:0.0}", &[f(2.567)]), "2.6");
        assert_eq!(format_net_values("{0:0.0}", &[f(7.26)]), "7.3");
        assert_eq!(format_net_values("{0:0.0}", &[f(1.25)]), "1.2");
        assert_eq!(format_net_values("{0:0.00}", &[f(5.5)]), "5.50");
        assert_eq!(format_net_values("{0:#.##}", &[f(5.5)]), "5.5");
        assert_eq!(format_net_values("{0:0000}", &[f(1.25)]), "0001");
        assert_eq!(format_net_values("{0:0%}", &[i(5)]), "500%");
        assert_eq!(format_net_values("{0:0%}", &[f(0.5)]), "50%");
        assert_eq!(format_net_values("{0:+0.0;-#.0}", &[f(-2.5)]), "-2.5");
        assert_eq!(format_net_values("{0:\"x\"0}", &[i(5)]), "x5");
        assert_eq!(format_net_values("{0 ,5}", &[i(42)]), "   42");
        assert_eq!(format_net_values("{0, 5}", &[i(42)]), "   42");
    }

    /// .NET Core 3.0+ (`VariableText.cs:109` -> `StringBuilder.AppendFormat`):
    /// `G0`/`G` is the shortest round-trippable string, and standard
    /// specifiers round the exact binary value ties-to-even (`.NET Core`
    /// `Dragon4Double`/`RoundNumber`), so `2.675` -> "2.67" and the exact tie
    /// `0.125` -> "0.12", `2.5` at `N0` -> "2" (never the .NET Framework G15
    /// double rounding, which printed "2.68"/"0.13"/"3").
    #[test]
    fn standard_precision_and_rounding_follow_dotnet_core() {
        assert_eq!(format_net("{0:G0}", &["1234.5".into()]), "1234.5");
        assert_eq!(format_net("{0:G0}", &["1234".into()]), "1234");
        assert_eq!(format_net("{0:F2}", &["2.675".into()]), "2.67");
        assert_eq!(format_net("{0:F2}", &["0.125".into()]), "0.12");
        assert_eq!(format_net("{0:F2}", &["0.135".into()]), "0.14");
        assert_eq!(format_net("{0:N0}", &["2.5".into()]), "2");
        // Rust's exact formatter and .NET Core both use ties-to-even.
        assert_eq!(format_net("{0:F0}", &["0.5".into()]), "0");
        assert_eq!(format_net("{0:F0}", &["1.5".into()]), "2");
        // `P` shifts the exact decimal digits by two places (no binary *100):
        // 0.125 * 100 = 12.5 -> ties-to-even 12%.
        assert_eq!(format_net("{0:P0}", &["0.125".into()]), "12%");
        assert_eq!(format_net("{0:P2}", &["0.29".into()]), "29.00%");
    }

    /// .NET Core 3.0+ `double.ToString()` (`VariableText.cs:109`): the
    /// shortest round-trippable string, not .NET Framework `G15`:
    /// `1/3` has 16 significant digits, the general fixed/scientific switch
    /// uses `-3..=max(digits, 17)` (`FormatGeneral`), and `-0.0` keeps its
    /// sign.
    #[test]
    fn default_double_format_is_shortest_round_trip() {
        use super::format_net_double;
        use super::Substitution;
        assert_eq!(
            Substitution::Float(1.0 / 3.0).display(),
            "0.3333333333333333"
        );
        assert_eq!(
            Substitution::Float(std::f64::consts::PI).display(),
            "3.141592653589793"
        );
        assert_eq!(format_net_double(2.675), "2.675");
        assert_eq!(format_net_double(1e15), "1000000000000000");
        assert_eq!(format_net_double(1e-4), "0.0001");
        assert_eq!(format_net_double(1e-5), "1E-05");
        assert_eq!(format_net_double(-0.0), "-0");
        // `G<n>` respects the precision and keeps exact binary digits:
        // `G17` of 1 trims to "1"; `G20` of PI is the documented .NET Core
        // output `3.141592653589793116`.
        assert_eq!(format_net("{0:G17}", &["1".into()]), "1");
        assert_eq!(format_net("{0:G3}", &["1234.5".into()]), "1.23E+03");
        assert_eq!(
            format_net("{0:G20}", &["3.141592653589793".into()]),
            "3.141592653589793116"
        );
    }

    /// `{(?!?)?([a-zA-Z][\w\.]*)}`: the name body is .NET `\w` = `L*`, `Mn`,
    /// `Nd`, `Pc` (`VariableText.cs:29`), so a non-ASCII substitution name is
    /// a token, combining marks / connector punctuation are accepted (verified
    /// on .NET: U+0301 true, U+203F true), while `No`/`Nl`/`Mc` are not
    /// (superscript two false, Roman numeral one false, Devanagari AA false).
    #[test]
    fn unicode_substitution_names_match_the_csharp_regex() {
        use super::{Substitution, VariableText};
        let text = VariableText::try_create("{Grüßer}").expect("token");
        let formatted =
            text.try_format(&|name: &str| Some(Substitution::Text(name.to_string())));
        assert_eq!(formatted.as_deref(), Some("Grüßer"));

        // `Mn` (U+0301) and `Pc` (U+203F) are in the .NET `\w` class.
        let combining = VariableText::try_create("{A\u{0301}}").expect("Mn token");
        let formatted = combining
            .try_format(&|name: &str| Some(Substitution::Text(name.to_string())));
        assert_eq!(formatted.as_deref(), Some("A\u{0301}"));
        let connector = VariableText::try_create("{A\u{203F}}").expect("Pc token");
        let formatted = connector
            .try_format(&|name: &str| Some(Substitution::Text(name.to_string())));
        assert_eq!(formatted.as_deref(), Some("A\u{203F}"));

        // `No` (superscript two), `Nl` (Roman numeral one) and `Mc`
        // (Devanagari vowel sign AA) are outside .NET `\w`.
        assert!(VariableText::try_create("{A\u{00B2}}").is_none());
        assert!(VariableText::try_create("{A\u{2160}}").is_none());
        assert!(VariableText::try_create("{A\u{093E}}").is_none());
    }

    /// `{index[,alignment][:spec]}`: `alignment` is the total field width, so a
    /// positive width right-aligns and a negative one left-aligns
    /// (`String.Format("{0,5}", 42)` = "   42"; `Main.cs:41953` pads a
    /// one-digit candidate with `"{0,2}"` = " 1").
    #[test]
    fn alignment_pads_the_argument() {
        assert_eq!(format_net("{0,5}", &["42".into()]), "   42");
        assert_eq!(format_net("{0,3}", &["42".into()]), " 42");
        assert_eq!(format_net("{0,-5}", &["42".into()]), "42   ");
        assert_eq!(format_net("{0,5:N0}", &["1234".into()]), "1,234");
        assert_eq!(format_net("{0,-6:N0}", &["1234".into()]), "1,234 ");
        // `string.Format` measures the field in UTF-16 code units, so a
        // non-BMP character counts as two (`"😀".Length == 2`) and the
        // 5-wide field pads three spaces, not four.
        assert_eq!(format_net("{0,5}", &["\u{1F600}".into()]), "   \u{1F600}");
        assert_eq!(format_net("{0,-5}", &["\u{1F600}".into()]), "\u{1F600}   ");
    }
}

/// True for a .NET regex `\w` character: the default (non-ECMAScript) class
/// `[\p{Ll}\p{Lu}\p{Lt}\p{Lm}\p{Lo}\p{Mn}\p{Nd}\p{Pc}]` used by
/// `VariableText.cs:29` and `LanguageManager.cs:161`.
pub(super) fn is_net_word_char(c: char) -> bool {
    let cp = c as u32;
    let i = NET_WORD_RANGES.partition_point(|&(_, hi)| hi < cp);
    NET_WORD_RANGES.get(i).is_some_and(|&(lo, _)| cp >= lo)
}

/// Sorted inclusive code-point ranges of the .NET `\w` categories (`Ll`, `Lu`,
/// `Lt`, `Lm`, `Lo`, `Mn`, `Nd`, `Pc`), generated from the Unicode 17.0
/// general-category database.
const NET_WORD_RANGES: &[(u32, u32)] = &[
    (0x0030, 0x0039), (0x0041, 0x005A), (0x005F, 0x005F), (0x0061, 0x007A),
    (0x00AA, 0x00AA), (0x00B5, 0x00B5), (0x00BA, 0x00BA), (0x00C0, 0x00D6),
    (0x00D8, 0x00F6), (0x00F8, 0x02C1), (0x02C6, 0x02D1), (0x02E0, 0x02E4),
    (0x02EC, 0x02EC), (0x02EE, 0x02EE), (0x0300, 0x0374), (0x0376, 0x0377),
    (0x037A, 0x037D), (0x037F, 0x037F), (0x0386, 0x0386), (0x0388, 0x038A),
    (0x038C, 0x038C), (0x038E, 0x03A1), (0x03A3, 0x03F5), (0x03F7, 0x0481),
    (0x0483, 0x0487), (0x048A, 0x052F), (0x0531, 0x0556), (0x0559, 0x0559),
    (0x0560, 0x0588), (0x0591, 0x05BD), (0x05BF, 0x05BF), (0x05C1, 0x05C2),
    (0x05C4, 0x05C5), (0x05C7, 0x05C7), (0x05D0, 0x05EA), (0x05EF, 0x05F2),
    (0x0610, 0x061A), (0x0620, 0x0669), (0x066E, 0x06D3), (0x06D5, 0x06DC),
    (0x06DF, 0x06E8), (0x06EA, 0x06FC), (0x06FF, 0x06FF), (0x0710, 0x074A),
    (0x074D, 0x07B1), (0x07C0, 0x07F5), (0x07FA, 0x07FA), (0x07FD, 0x07FD),
    (0x0800, 0x082D), (0x0840, 0x085B), (0x0860, 0x086A), (0x0870, 0x0887),
    (0x0889, 0x088F), (0x0897, 0x08E1), (0x08E3, 0x0902), (0x0904, 0x093A),
    (0x093C, 0x093D), (0x0941, 0x0948), (0x094D, 0x094D), (0x0950, 0x0963),
    (0x0966, 0x096F), (0x0971, 0x0981), (0x0985, 0x098C), (0x098F, 0x0990),
    (0x0993, 0x09A8), (0x09AA, 0x09B0), (0x09B2, 0x09B2), (0x09B6, 0x09B9),
    (0x09BC, 0x09BD), (0x09C1, 0x09C4), (0x09CD, 0x09CE), (0x09DC, 0x09DD),
    (0x09DF, 0x09E3), (0x09E6, 0x09F1), (0x09FC, 0x09FC), (0x09FE, 0x09FE),
    (0x0A01, 0x0A02), (0x0A05, 0x0A0A), (0x0A0F, 0x0A10), (0x0A13, 0x0A28),
    (0x0A2A, 0x0A30), (0x0A32, 0x0A33), (0x0A35, 0x0A36), (0x0A38, 0x0A39),
    (0x0A3C, 0x0A3C), (0x0A41, 0x0A42), (0x0A47, 0x0A48), (0x0A4B, 0x0A4D),
    (0x0A51, 0x0A51), (0x0A59, 0x0A5C), (0x0A5E, 0x0A5E), (0x0A66, 0x0A75),
    (0x0A81, 0x0A82), (0x0A85, 0x0A8D), (0x0A8F, 0x0A91), (0x0A93, 0x0AA8),
    (0x0AAA, 0x0AB0), (0x0AB2, 0x0AB3), (0x0AB5, 0x0AB9), (0x0ABC, 0x0ABD),
    (0x0AC1, 0x0AC5), (0x0AC7, 0x0AC8), (0x0ACD, 0x0ACD), (0x0AD0, 0x0AD0),
    (0x0AE0, 0x0AE3), (0x0AE6, 0x0AEF), (0x0AF9, 0x0AFF), (0x0B01, 0x0B01),
    (0x0B05, 0x0B0C), (0x0B0F, 0x0B10), (0x0B13, 0x0B28), (0x0B2A, 0x0B30),
    (0x0B32, 0x0B33), (0x0B35, 0x0B39), (0x0B3C, 0x0B3D), (0x0B3F, 0x0B3F),
    (0x0B41, 0x0B44), (0x0B4D, 0x0B4D), (0x0B55, 0x0B56), (0x0B5C, 0x0B5D),
    (0x0B5F, 0x0B63), (0x0B66, 0x0B6F), (0x0B71, 0x0B71), (0x0B82, 0x0B83),
    (0x0B85, 0x0B8A), (0x0B8E, 0x0B90), (0x0B92, 0x0B95), (0x0B99, 0x0B9A),
    (0x0B9C, 0x0B9C), (0x0B9E, 0x0B9F), (0x0BA3, 0x0BA4), (0x0BA8, 0x0BAA),
    (0x0BAE, 0x0BB9), (0x0BC0, 0x0BC0), (0x0BCD, 0x0BCD), (0x0BD0, 0x0BD0),
    (0x0BE6, 0x0BEF), (0x0C00, 0x0C00), (0x0C04, 0x0C0C), (0x0C0E, 0x0C10),
    (0x0C12, 0x0C28), (0x0C2A, 0x0C39), (0x0C3C, 0x0C40), (0x0C46, 0x0C48),
    (0x0C4A, 0x0C4D), (0x0C55, 0x0C56), (0x0C58, 0x0C5A), (0x0C5C, 0x0C5D),
    (0x0C60, 0x0C63), (0x0C66, 0x0C6F), (0x0C80, 0x0C81), (0x0C85, 0x0C8C),
    (0x0C8E, 0x0C90), (0x0C92, 0x0CA8), (0x0CAA, 0x0CB3), (0x0CB5, 0x0CB9),
    (0x0CBC, 0x0CBD), (0x0CBF, 0x0CBF), (0x0CC6, 0x0CC6), (0x0CCC, 0x0CCD),
    (0x0CDC, 0x0CDE), (0x0CE0, 0x0CE3), (0x0CE6, 0x0CEF), (0x0CF1, 0x0CF2),
    (0x0D00, 0x0D01), (0x0D04, 0x0D0C), (0x0D0E, 0x0D10), (0x0D12, 0x0D3D),
    (0x0D41, 0x0D44), (0x0D4D, 0x0D4E), (0x0D54, 0x0D56), (0x0D5F, 0x0D63),
    (0x0D66, 0x0D6F), (0x0D7A, 0x0D7F), (0x0D81, 0x0D81), (0x0D85, 0x0D96),
    (0x0D9A, 0x0DB1), (0x0DB3, 0x0DBB), (0x0DBD, 0x0DBD), (0x0DC0, 0x0DC6),
    (0x0DCA, 0x0DCA), (0x0DD2, 0x0DD4), (0x0DD6, 0x0DD6), (0x0DE6, 0x0DEF),
    (0x0E01, 0x0E3A), (0x0E40, 0x0E4E), (0x0E50, 0x0E59), (0x0E81, 0x0E82),
    (0x0E84, 0x0E84), (0x0E86, 0x0E8A), (0x0E8C, 0x0EA3), (0x0EA5, 0x0EA5),
    (0x0EA7, 0x0EBD), (0x0EC0, 0x0EC4), (0x0EC6, 0x0EC6), (0x0EC8, 0x0ECE),
    (0x0ED0, 0x0ED9), (0x0EDC, 0x0EDF), (0x0F00, 0x0F00), (0x0F18, 0x0F19),
    (0x0F20, 0x0F29), (0x0F35, 0x0F35), (0x0F37, 0x0F37), (0x0F39, 0x0F39),
    (0x0F40, 0x0F47), (0x0F49, 0x0F6C), (0x0F71, 0x0F7E), (0x0F80, 0x0F84),
    (0x0F86, 0x0F97), (0x0F99, 0x0FBC), (0x0FC6, 0x0FC6), (0x1000, 0x102A),
    (0x102D, 0x1030), (0x1032, 0x1037), (0x1039, 0x103A), (0x103D, 0x1049),
    (0x1050, 0x1055), (0x1058, 0x1061), (0x1065, 0x1066), (0x106E, 0x1082),
    (0x1085, 0x1086), (0x108D, 0x108E), (0x1090, 0x1099), (0x109D, 0x109D),
    (0x10A0, 0x10C5), (0x10C7, 0x10C7), (0x10CD, 0x10CD), (0x10D0, 0x10FA),
    (0x10FC, 0x1248), (0x124A, 0x124D), (0x1250, 0x1256), (0x1258, 0x1258),
    (0x125A, 0x125D), (0x1260, 0x1288), (0x128A, 0x128D), (0x1290, 0x12B0),
    (0x12B2, 0x12B5), (0x12B8, 0x12BE), (0x12C0, 0x12C0), (0x12C2, 0x12C5),
    (0x12C8, 0x12D6), (0x12D8, 0x1310), (0x1312, 0x1315), (0x1318, 0x135A),
    (0x135D, 0x135F), (0x1380, 0x138F), (0x13A0, 0x13F5), (0x13F8, 0x13FD),
    (0x1401, 0x166C), (0x166F, 0x167F), (0x1681, 0x169A), (0x16A0, 0x16EA),
    (0x16F1, 0x16F8), (0x1700, 0x1714), (0x171F, 0x1733), (0x1740, 0x1753),
    (0x1760, 0x176C), (0x176E, 0x1770), (0x1772, 0x1773), (0x1780, 0x17B5),
    (0x17B7, 0x17BD), (0x17C6, 0x17C6), (0x17C9, 0x17D3), (0x17D7, 0x17D7),
    (0x17DC, 0x17DD), (0x17E0, 0x17E9), (0x180B, 0x180D), (0x180F, 0x1819),
    (0x1820, 0x1878), (0x1880, 0x18AA), (0x18B0, 0x18F5), (0x1900, 0x191E),
    (0x1920, 0x1922), (0x1927, 0x1928), (0x1932, 0x1932), (0x1939, 0x193B),
    (0x1946, 0x196D), (0x1970, 0x1974), (0x1980, 0x19AB), (0x19B0, 0x19C9),
    (0x19D0, 0x19D9), (0x1A00, 0x1A18), (0x1A1B, 0x1A1B), (0x1A20, 0x1A54),
    (0x1A56, 0x1A56), (0x1A58, 0x1A5E), (0x1A60, 0x1A60), (0x1A62, 0x1A62),
    (0x1A65, 0x1A6C), (0x1A73, 0x1A7C), (0x1A7F, 0x1A89), (0x1A90, 0x1A99),
    (0x1AA7, 0x1AA7), (0x1AB0, 0x1ABD), (0x1ABF, 0x1ADD), (0x1AE0, 0x1AEB),
    (0x1B00, 0x1B03), (0x1B05, 0x1B34), (0x1B36, 0x1B3A), (0x1B3C, 0x1B3C),
    (0x1B42, 0x1B42), (0x1B45, 0x1B4C), (0x1B50, 0x1B59), (0x1B6B, 0x1B73),
    (0x1B80, 0x1B81), (0x1B83, 0x1BA0), (0x1BA2, 0x1BA5), (0x1BA8, 0x1BA9),
    (0x1BAB, 0x1BE6), (0x1BE8, 0x1BE9), (0x1BED, 0x1BED), (0x1BEF, 0x1BF1),
    (0x1C00, 0x1C23), (0x1C2C, 0x1C33), (0x1C36, 0x1C37), (0x1C40, 0x1C49),
    (0x1C4D, 0x1C7D), (0x1C80, 0x1C8A), (0x1C90, 0x1CBA), (0x1CBD, 0x1CBF),
    (0x1CD0, 0x1CD2), (0x1CD4, 0x1CE0), (0x1CE2, 0x1CF6), (0x1CF8, 0x1CFA),
    (0x1D00, 0x1F15), (0x1F18, 0x1F1D), (0x1F20, 0x1F45), (0x1F48, 0x1F4D),
    (0x1F50, 0x1F57), (0x1F59, 0x1F59), (0x1F5B, 0x1F5B), (0x1F5D, 0x1F5D),
    (0x1F5F, 0x1F7D), (0x1F80, 0x1FB4), (0x1FB6, 0x1FBC), (0x1FBE, 0x1FBE),
    (0x1FC2, 0x1FC4), (0x1FC6, 0x1FCC), (0x1FD0, 0x1FD3), (0x1FD6, 0x1FDB),
    (0x1FE0, 0x1FEC), (0x1FF2, 0x1FF4), (0x1FF6, 0x1FFC), (0x203F, 0x2040),
    (0x2054, 0x2054), (0x2071, 0x2071), (0x207F, 0x207F), (0x2090, 0x209C),
    (0x20D0, 0x20DC), (0x20E1, 0x20E1), (0x20E5, 0x20F0), (0x2102, 0x2102),
    (0x2107, 0x2107), (0x210A, 0x2113), (0x2115, 0x2115), (0x2119, 0x211D),
    (0x2124, 0x2124), (0x2126, 0x2126), (0x2128, 0x2128), (0x212A, 0x212D),
    (0x212F, 0x2139), (0x213C, 0x213F), (0x2145, 0x2149), (0x214E, 0x214E),
    (0x2183, 0x2184), (0x2C00, 0x2CE4), (0x2CEB, 0x2CF3), (0x2D00, 0x2D25),
    (0x2D27, 0x2D27), (0x2D2D, 0x2D2D), (0x2D30, 0x2D67), (0x2D6F, 0x2D6F),
    (0x2D7F, 0x2D96), (0x2DA0, 0x2DA6), (0x2DA8, 0x2DAE), (0x2DB0, 0x2DB6),
    (0x2DB8, 0x2DBE), (0x2DC0, 0x2DC6), (0x2DC8, 0x2DCE), (0x2DD0, 0x2DD6),
    (0x2DD8, 0x2DDE), (0x2DE0, 0x2DFF), (0x2E2F, 0x2E2F), (0x3005, 0x3006),
    (0x302A, 0x302D), (0x3031, 0x3035), (0x303B, 0x303C), (0x3041, 0x3096),
    (0x3099, 0x309A), (0x309D, 0x309F), (0x30A1, 0x30FA), (0x30FC, 0x30FF),
    (0x3105, 0x312F), (0x3131, 0x318E), (0x31A0, 0x31BF), (0x31F0, 0x31FF),
    (0x3400, 0x4DBF), (0x4E00, 0xA48C), (0xA4D0, 0xA4FD), (0xA500, 0xA60C),
    (0xA610, 0xA62B), (0xA640, 0xA66F), (0xA674, 0xA67D), (0xA67F, 0xA6E5),
    (0xA6F0, 0xA6F1), (0xA717, 0xA71F), (0xA722, 0xA788), (0xA78B, 0xA7DC),
    (0xA7F1, 0xA822), (0xA825, 0xA826), (0xA82C, 0xA82C), (0xA840, 0xA873),
    (0xA882, 0xA8B3), (0xA8C4, 0xA8C5), (0xA8D0, 0xA8D9), (0xA8E0, 0xA8F7),
    (0xA8FB, 0xA8FB), (0xA8FD, 0xA92D), (0xA930, 0xA951), (0xA960, 0xA97C),
    (0xA980, 0xA982), (0xA984, 0xA9B3), (0xA9B6, 0xA9B9), (0xA9BC, 0xA9BD),
    (0xA9CF, 0xA9D9), (0xA9E0, 0xA9FE), (0xAA00, 0xAA2E), (0xAA31, 0xAA32),
    (0xAA35, 0xAA36), (0xAA40, 0xAA4C), (0xAA50, 0xAA59), (0xAA60, 0xAA76),
    (0xAA7A, 0xAA7A), (0xAA7C, 0xAA7C), (0xAA7E, 0xAAC2), (0xAADB, 0xAADD),
    (0xAAE0, 0xAAEA), (0xAAEC, 0xAAED), (0xAAF2, 0xAAF4), (0xAAF6, 0xAAF6),
    (0xAB01, 0xAB06), (0xAB09, 0xAB0E), (0xAB11, 0xAB16), (0xAB20, 0xAB26),
    (0xAB28, 0xAB2E), (0xAB30, 0xAB5A), (0xAB5C, 0xAB69), (0xAB70, 0xABE2),
    (0xABE5, 0xABE5), (0xABE8, 0xABE8), (0xABED, 0xABED), (0xABF0, 0xABF9),
    (0xAC00, 0xD7A3), (0xD7B0, 0xD7C6), (0xD7CB, 0xD7FB), (0xF900, 0xFA6D),
    (0xFA70, 0xFAD9), (0xFB00, 0xFB06), (0xFB13, 0xFB17), (0xFB1D, 0xFB28),
    (0xFB2A, 0xFB36), (0xFB38, 0xFB3C), (0xFB3E, 0xFB3E), (0xFB40, 0xFB41),
    (0xFB43, 0xFB44), (0xFB46, 0xFBB1), (0xFBD3, 0xFD3D), (0xFD50, 0xFD8F),
    (0xFD92, 0xFDC7), (0xFDF0, 0xFDFB), (0xFE00, 0xFE0F), (0xFE20, 0xFE2F),
    (0xFE33, 0xFE34), (0xFE4D, 0xFE4F), (0xFE70, 0xFE74), (0xFE76, 0xFEFC),
    (0xFF10, 0xFF19), (0xFF21, 0xFF3A), (0xFF3F, 0xFF3F), (0xFF41, 0xFF5A),
    (0xFF66, 0xFFBE), (0xFFC2, 0xFFC7), (0xFFCA, 0xFFCF), (0xFFD2, 0xFFD7),
    (0xFFDA, 0xFFDC), (0x10000, 0x1000B), (0x1000D, 0x10026), (0x10028, 0x1003A),
    (0x1003C, 0x1003D), (0x1003F, 0x1004D), (0x10050, 0x1005D), (0x10080, 0x100FA),
    (0x101FD, 0x101FD), (0x10280, 0x1029C), (0x102A0, 0x102D0), (0x102E0, 0x102E0),
    (0x10300, 0x1031F), (0x1032D, 0x10340), (0x10342, 0x10349), (0x10350, 0x1037A),
    (0x10380, 0x1039D), (0x103A0, 0x103C3), (0x103C8, 0x103CF), (0x10400, 0x1049D),
    (0x104A0, 0x104A9), (0x104B0, 0x104D3), (0x104D8, 0x104FB), (0x10500, 0x10527),
    (0x10530, 0x10563), (0x10570, 0x1057A), (0x1057C, 0x1058A), (0x1058C, 0x10592),
    (0x10594, 0x10595), (0x10597, 0x105A1), (0x105A3, 0x105B1), (0x105B3, 0x105B9),
    (0x105BB, 0x105BC), (0x105C0, 0x105F3), (0x10600, 0x10736), (0x10740, 0x10755),
    (0x10760, 0x10767), (0x10780, 0x10785), (0x10787, 0x107B0), (0x107B2, 0x107BA),
    (0x10800, 0x10805), (0x10808, 0x10808), (0x1080A, 0x10835), (0x10837, 0x10838),
    (0x1083C, 0x1083C), (0x1083F, 0x10855), (0x10860, 0x10876), (0x10880, 0x1089E),
    (0x108E0, 0x108F2), (0x108F4, 0x108F5), (0x10900, 0x10915), (0x10920, 0x10939),
    (0x10940, 0x10959), (0x10980, 0x109B7), (0x109BE, 0x109BF), (0x10A00, 0x10A03),
    (0x10A05, 0x10A06), (0x10A0C, 0x10A13), (0x10A15, 0x10A17), (0x10A19, 0x10A35),
    (0x10A38, 0x10A3A), (0x10A3F, 0x10A3F), (0x10A60, 0x10A7C), (0x10A80, 0x10A9C),
    (0x10AC0, 0x10AC7), (0x10AC9, 0x10AE6), (0x10B00, 0x10B35), (0x10B40, 0x10B55),
    (0x10B60, 0x10B72), (0x10B80, 0x10B91), (0x10C00, 0x10C48), (0x10C80, 0x10CB2),
    (0x10CC0, 0x10CF2), (0x10D00, 0x10D27), (0x10D30, 0x10D39), (0x10D40, 0x10D65),
    (0x10D69, 0x10D6D), (0x10D6F, 0x10D85), (0x10E80, 0x10EA9), (0x10EAB, 0x10EAC),
    (0x10EB0, 0x10EB1), (0x10EC2, 0x10EC7), (0x10EFA, 0x10F1C), (0x10F27, 0x10F27),
    (0x10F30, 0x10F50), (0x10F70, 0x10F85), (0x10FB0, 0x10FC4), (0x10FE0, 0x10FF6),
    (0x11001, 0x11001), (0x11003, 0x11046), (0x11066, 0x11075), (0x1107F, 0x11081),
    (0x11083, 0x110AF), (0x110B3, 0x110B6), (0x110B9, 0x110BA), (0x110C2, 0x110C2),
    (0x110D0, 0x110E8), (0x110F0, 0x110F9), (0x11100, 0x1112B), (0x1112D, 0x11134),
    (0x11136, 0x1113F), (0x11144, 0x11144), (0x11147, 0x11147), (0x11150, 0x11173),
    (0x11176, 0x11176), (0x11180, 0x11181), (0x11183, 0x111B2), (0x111B6, 0x111BE),
    (0x111C1, 0x111C4), (0x111C9, 0x111CC), (0x111CF, 0x111DA), (0x111DC, 0x111DC),
    (0x11200, 0x11211), (0x11213, 0x1122B), (0x1122F, 0x11231), (0x11234, 0x11234),
    (0x11236, 0x11237), (0x1123E, 0x11241), (0x11280, 0x11286), (0x11288, 0x11288),
    (0x1128A, 0x1128D), (0x1128F, 0x1129D), (0x1129F, 0x112A8), (0x112B0, 0x112DF),
    (0x112E3, 0x112EA), (0x112F0, 0x112F9), (0x11300, 0x11301), (0x11305, 0x1130C),
    (0x1130F, 0x11310), (0x11313, 0x11328), (0x1132A, 0x11330), (0x11332, 0x11333),
    (0x11335, 0x11339), (0x1133B, 0x1133D), (0x11340, 0x11340), (0x11350, 0x11350),
    (0x1135D, 0x11361), (0x11366, 0x1136C), (0x11370, 0x11374), (0x11380, 0x11389),
    (0x1138B, 0x1138B), (0x1138E, 0x1138E), (0x11390, 0x113B5), (0x113B7, 0x113B7),
    (0x113BB, 0x113C0), (0x113CE, 0x113CE), (0x113D0, 0x113D3), (0x113E1, 0x113E2),
    (0x11400, 0x11434), (0x11438, 0x1143F), (0x11442, 0x11444), (0x11446, 0x1144A),
    (0x11450, 0x11459), (0x1145E, 0x11461), (0x11480, 0x114AF), (0x114B3, 0x114B8),
    (0x114BA, 0x114BA), (0x114BF, 0x114C0), (0x114C2, 0x114C5), (0x114C7, 0x114C7),
    (0x114D0, 0x114D9), (0x11580, 0x115AE), (0x115B2, 0x115B5), (0x115BC, 0x115BD),
    (0x115BF, 0x115C0), (0x115D8, 0x115DD), (0x11600, 0x1162F), (0x11633, 0x1163A),
    (0x1163D, 0x1163D), (0x1163F, 0x11640), (0x11644, 0x11644), (0x11650, 0x11659),
    (0x11680, 0x116AB), (0x116AD, 0x116AD), (0x116B0, 0x116B5), (0x116B7, 0x116B8),
    (0x116C0, 0x116C9), (0x116D0, 0x116E3), (0x11700, 0x1171A), (0x1171D, 0x1171D),
    (0x1171F, 0x1171F), (0x11722, 0x11725), (0x11727, 0x1172B), (0x11730, 0x11739),
    (0x11740, 0x11746), (0x11800, 0x1182B), (0x1182F, 0x11837), (0x11839, 0x1183A),
    (0x118A0, 0x118E9), (0x118FF, 0x11906), (0x11909, 0x11909), (0x1190C, 0x11913),
    (0x11915, 0x11916), (0x11918, 0x1192F), (0x1193B, 0x1193C), (0x1193E, 0x1193F),
    (0x11941, 0x11941), (0x11943, 0x11943), (0x11950, 0x11959), (0x119A0, 0x119A7),
    (0x119AA, 0x119D0), (0x119D4, 0x119D7), (0x119DA, 0x119DB), (0x119E0, 0x119E1),
    (0x119E3, 0x119E3), (0x11A00, 0x11A38), (0x11A3A, 0x11A3E), (0x11A47, 0x11A47),
    (0x11A50, 0x11A56), (0x11A59, 0x11A96), (0x11A98, 0x11A99), (0x11A9D, 0x11A9D),
    (0x11AB0, 0x11AF8), (0x11B60, 0x11B60), (0x11B62, 0x11B64), (0x11B66, 0x11B66),
    (0x11BC0, 0x11BE0), (0x11BF0, 0x11BF9), (0x11C00, 0x11C08), (0x11C0A, 0x11C2E),
    (0x11C30, 0x11C36), (0x11C38, 0x11C3D), (0x11C3F, 0x11C40), (0x11C50, 0x11C59),
    (0x11C72, 0x11C8F), (0x11C92, 0x11CA7), (0x11CAA, 0x11CB0), (0x11CB2, 0x11CB3),
    (0x11CB5, 0x11CB6), (0x11D00, 0x11D06), (0x11D08, 0x11D09), (0x11D0B, 0x11D36),
    (0x11D3A, 0x11D3A), (0x11D3C, 0x11D3D), (0x11D3F, 0x11D47), (0x11D50, 0x11D59),
    (0x11D60, 0x11D65), (0x11D67, 0x11D68), (0x11D6A, 0x11D89), (0x11D90, 0x11D91),
    (0x11D95, 0x11D95), (0x11D97, 0x11D98), (0x11DA0, 0x11DA9), (0x11DB0, 0x11DDB),
    (0x11DE0, 0x11DE9), (0x11EE0, 0x11EF4), (0x11F00, 0x11F02), (0x11F04, 0x11F10),
    (0x11F12, 0x11F33), (0x11F36, 0x11F3A), (0x11F40, 0x11F40), (0x11F42, 0x11F42),
    (0x11F50, 0x11F5A), (0x11FB0, 0x11FB0), (0x12000, 0x12399), (0x12480, 0x12543),
    (0x12F90, 0x12FF0), (0x13000, 0x1342F), (0x13440, 0x13455), (0x13460, 0x143FA),
    (0x14400, 0x14646), (0x16100, 0x16129), (0x1612D, 0x16139), (0x16800, 0x16A38),
    (0x16A40, 0x16A5E), (0x16A60, 0x16A69), (0x16A70, 0x16ABE), (0x16AC0, 0x16AC9),
    (0x16AD0, 0x16AED), (0x16AF0, 0x16AF4), (0x16B00, 0x16B36), (0x16B40, 0x16B43),
    (0x16B50, 0x16B59), (0x16B63, 0x16B77), (0x16B7D, 0x16B8F), (0x16D40, 0x16D6C),
    (0x16D70, 0x16D79), (0x16E40, 0x16E7F), (0x16EA0, 0x16EB8), (0x16EBB, 0x16ED3),
    (0x16F00, 0x16F4A), (0x16F4F, 0x16F50), (0x16F8F, 0x16F9F), (0x16FE0, 0x16FE1),
    (0x16FE3, 0x16FE4), (0x16FF2, 0x16FF3), (0x17000, 0x18CD5), (0x18CFF, 0x18D1E),
    (0x18D80, 0x18DF2), (0x1AFF0, 0x1AFF3), (0x1AFF5, 0x1AFFB), (0x1AFFD, 0x1AFFE),
    (0x1B000, 0x1B122), (0x1B132, 0x1B132), (0x1B150, 0x1B152), (0x1B155, 0x1B155),
    (0x1B164, 0x1B167), (0x1B170, 0x1B2FB), (0x1BC00, 0x1BC6A), (0x1BC70, 0x1BC7C),
    (0x1BC80, 0x1BC88), (0x1BC90, 0x1BC99), (0x1BC9D, 0x1BC9E), (0x1CCF0, 0x1CCF9),
    (0x1CF00, 0x1CF2D), (0x1CF30, 0x1CF46), (0x1D167, 0x1D169), (0x1D17B, 0x1D182),
    (0x1D185, 0x1D18B), (0x1D1AA, 0x1D1AD), (0x1D242, 0x1D244), (0x1D400, 0x1D454),
    (0x1D456, 0x1D49C), (0x1D49E, 0x1D49F), (0x1D4A2, 0x1D4A2), (0x1D4A5, 0x1D4A6),
    (0x1D4A9, 0x1D4AC), (0x1D4AE, 0x1D4B9), (0x1D4BB, 0x1D4BB), (0x1D4BD, 0x1D4C3),
    (0x1D4C5, 0x1D505), (0x1D507, 0x1D50A), (0x1D50D, 0x1D514), (0x1D516, 0x1D51C),
    (0x1D51E, 0x1D539), (0x1D53B, 0x1D53E), (0x1D540, 0x1D544), (0x1D546, 0x1D546),
    (0x1D54A, 0x1D550), (0x1D552, 0x1D6A5), (0x1D6A8, 0x1D6C0), (0x1D6C2, 0x1D6DA),
    (0x1D6DC, 0x1D6FA), (0x1D6FC, 0x1D714), (0x1D716, 0x1D734), (0x1D736, 0x1D74E),
    (0x1D750, 0x1D76E), (0x1D770, 0x1D788), (0x1D78A, 0x1D7A8), (0x1D7AA, 0x1D7C2),
    (0x1D7C4, 0x1D7CB), (0x1D7CE, 0x1D7FF), (0x1DA00, 0x1DA36), (0x1DA3B, 0x1DA6C),
    (0x1DA75, 0x1DA75), (0x1DA84, 0x1DA84), (0x1DA9B, 0x1DA9F), (0x1DAA1, 0x1DAAF),
    (0x1DF00, 0x1DF1E), (0x1DF25, 0x1DF2A), (0x1E000, 0x1E006), (0x1E008, 0x1E018),
    (0x1E01B, 0x1E021), (0x1E023, 0x1E024), (0x1E026, 0x1E02A), (0x1E030, 0x1E06D),
    (0x1E08F, 0x1E08F), (0x1E100, 0x1E12C), (0x1E130, 0x1E13D), (0x1E140, 0x1E149),
    (0x1E14E, 0x1E14E), (0x1E290, 0x1E2AE), (0x1E2C0, 0x1E2F9), (0x1E4D0, 0x1E4F9),
    (0x1E5D0, 0x1E5FA), (0x1E6C0, 0x1E6DE), (0x1E6E0, 0x1E6F5), (0x1E6FE, 0x1E6FF),
    (0x1E7E0, 0x1E7E6), (0x1E7E8, 0x1E7EB), (0x1E7ED, 0x1E7EE), (0x1E7F0, 0x1E7FE),
    (0x1E800, 0x1E8C4), (0x1E8D0, 0x1E8D6), (0x1E900, 0x1E94B), (0x1E950, 0x1E959),
    (0x1EE00, 0x1EE03), (0x1EE05, 0x1EE1F), (0x1EE21, 0x1EE22), (0x1EE24, 0x1EE24),
    (0x1EE27, 0x1EE27), (0x1EE29, 0x1EE32), (0x1EE34, 0x1EE37), (0x1EE39, 0x1EE39),
    (0x1EE3B, 0x1EE3B), (0x1EE42, 0x1EE42), (0x1EE47, 0x1EE47), (0x1EE49, 0x1EE49),
    (0x1EE4B, 0x1EE4B), (0x1EE4D, 0x1EE4F), (0x1EE51, 0x1EE52), (0x1EE54, 0x1EE54),
    (0x1EE57, 0x1EE57), (0x1EE59, 0x1EE59), (0x1EE5B, 0x1EE5B), (0x1EE5D, 0x1EE5D),
    (0x1EE5F, 0x1EE5F), (0x1EE61, 0x1EE62), (0x1EE64, 0x1EE64), (0x1EE67, 0x1EE6A),
    (0x1EE6C, 0x1EE72), (0x1EE74, 0x1EE77), (0x1EE79, 0x1EE7C), (0x1EE7E, 0x1EE7E),
    (0x1EE80, 0x1EE89), (0x1EE8B, 0x1EE9B), (0x1EEA1, 0x1EEA3), (0x1EEA5, 0x1EEA9),
    (0x1EEAB, 0x1EEBB), (0x1FBF0, 0x1FBF9), (0x20000, 0x2A6DF), (0x2A700, 0x2B81D),
    (0x2B820, 0x2CEAD), (0x2CEB0, 0x2EBE0), (0x2EBF0, 0x2EE5D), (0x2F800, 0x2FA1D),
    (0x30000, 0x3134A), (0x31350, 0x33479), (0xE0100, 0xE01EF),
];
