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
/// `N`, `G`, `E`, `P`, `X` under the active thread culture
/// (`LanguageManager.cs:97-98` sets `Thread.CurrentThread.CurrentCulture`
/// from the active `GameCulture`; `set_active_culture` mirrors it: `F`/`N`
/// use the culture's decimal/group separators, `P` its
/// `PercentPositivePattern`, special doubles its `NaN`/infinity symbols)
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
                    // A05-0179 / LocalizedText.cs:166-169: `string.Format`
                    // throws FormatException on `{0,}` / `{0,+5}` / `{0,D}`
                    // (alignment needs an ASCII-digit width); keep the token
                    // and mark it malformed like a missing index.
                    match width.parse::<u32>().ok().filter(|&w| w <= MAX_FORMAT_ALIGNMENT) {
                        Some(w) => {
                            alignment = Some(if negative { -(w as isize) } else { w as isize });
                            j = k;
                        }
                        None => {
                            malformed = true;
                            out.push('{');
                            i += 1;
                            continue;
                        }
                    }
                }
                skip_ws(&mut j);
                // C0646: the `:format` part is optional only as a whole.
                // Without the colon only whitespace may precede `}`; any other
                // text (`{0abc}`, `{0 5}`) throws FormatException in .NET.
                // Inside the spec a `{` is rejected and the item must close.
                let spec_start;
                if chars.get(j) == Some(&':') {
                    j += 1;
                    spec_start = j;
                    while let Some(&c) = chars.get(j) {
                        if c == '}' || c == '{' {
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
                } else {
                    if chars.get(j) != Some(&'}') {
                        malformed = true;
                        out.push('{');
                        i += 1;
                        continue;
                    }
                    spec_start = j;
                }
                let spec: String = chars[spec_start..j].iter().collect();
                match digits.parse::<usize>().ok().and_then(|n| args.get(n)) {
                    Some(a)
                        if matches!(a, FormatArg::Int(_) | FormatArg::Float(_))
                            && precision_spec_out_of_range(&spec) =>
                    {
                        // C0645: `{0:F999999999999}` is a FormatException in
                        // .NET (precision is an Int32; capped here to a
                        // practical width so the formatter cannot allocate
                        // gigabytes); keep the literal token and flag it.
                        malformed = true;
                        out.extend(chars[i..=j].iter());
                    }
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

/// .NET Core `float.ToString()` (`NetworkText.cs:37` boxes the `float` and
/// calls `ToString()`): the shortest round-trippable single (`FormatFloat` ->
/// `Dragon4` with precision -1), printed by the general rule with
/// `nMaxDigits = Math.Max(number.DigitsCount, MaxRoundTripDigits)` where
/// `Single.MaxRoundTripDigits` is 9, under the active thread culture (A05-0126
/// / `Main.cs:11252`: the Pumpkin/Frost Moon score substitution).
pub fn format_net_single(value: f32) -> String {
    let culture = active_culture();
    if let Some(special) = format_net_special(value as f64, culture) {
        return special;
    }
    let negative = value.is_sign_negative();
    if value == 0.0 {
        return if negative { "-0".to_string() } else { "0".to_string() };
    }
    let sci = format!("{:e}", value.abs());
    let (mantissa, exponent) = sci.split_once('e').unwrap_or((sci.as_str(), "0"));
    let digits: String = mantissa.chars().filter(|c| c.is_ascii_digit()).collect();
    let digits = digits.trim_end_matches('0');
    let digits = if digits.is_empty() { "0" } else { digits };
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let max_digits = digits.len().max(9);
    format_net_general_parts(negative, digits, exponent, max_digits, culture)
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
    // A05-0180: `format_net_special` already carries the sign (`-∞`).
    if let Some(special) = format_net_special(value, culture) {
        return special;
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
    // A05-0180: `format_net_special` already carries the sign (`-∞`).
    if let Some(special) = format_net_special(value, culture) {
        return special;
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

/// Practical ceilings for `string.Format` padding/precision (C0645). The C#
/// runtime bounds both by Int32; the port additionally rejects gigabytes of
/// padding or digits as malformed instead of attempting the allocation.
const MAX_FORMAT_ALIGNMENT: u32 = 1_000_000;
const MAX_FORMAT_PRECISION: usize = 100_000;

fn spec_precision(rest: &str) -> Option<Option<usize>> {
    if rest.is_empty() {
        return Some(None);
    }
    if !rest.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    match rest.parse::<u32>() {
        Ok(p) if (p as usize) <= MAX_FORMAT_PRECISION => Some(Some(p as usize)),
        _ => None,
    }
}

/// A standard numeric specifier whose precision digits overflow the practical
/// bound (`{0:F999999999999}`): .NET throws FormatException on such an
/// argument; the port keeps the literal token and marks the format malformed.
fn precision_spec_out_of_range(spec: &str) -> bool {
    match standard_shape(spec) {
        Some((_, rest)) => !rest.is_empty() && spec_precision(rest).is_none(),
        None => false,
    }
}

/// `value.ToString("G<precision>")` on an integral argument: `G`/`G0` keeps
/// the exact decimal digits (`long.MaxValue.ToString("G")` =
/// `"9223372036854775807"`, never the f64 `9.223372036854776E+18`); `G<n>`
/// keeps the exact digits when they fit `n` significant digits
/// (`9007199254740993.ToString("G17")`) and otherwise rounds to `n` of them.
fn format_net_general_int(value: i64, precision: Option<usize>, culture: FmtCulture) -> String {
    let digits = value.unsigned_abs().to_string();
    let p = match precision {
        None | Some(0) => return value.to_string(),
        Some(p) => p.clamp(1, 99),
    };
    if digits.len() <= p {
        return value.to_string();
    }
    format_net_general(value as f64, p, culture)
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
        'G' | 'g' => Some(format_net_general_int(value, precision, culture)),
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

/// Split a custom format spec into its `;`-separated sections the way .NET
/// `NumberToStringFormat` scans sections: a `\c` escape or a `'...'`/`"..."`
/// quoted literal hides its `;` from the split (`(5).ToString("0\;0")` =
/// "0;5", `(5).ToString("0"a;b"")` = "5a;b").
/// A05-0181 / LocalizedText.cs:166-169 (`string.Format`).
fn split_custom_sections(spec: &str) -> Vec<&str> {
    let raw: Vec<(usize, char)> = spec.char_indices().collect();
    let mut sections = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < raw.len() {
        match raw[i].1 {
            '\\' => i += 1,
            quote @ ('\'' | '"') => {
                i += 1;
                while i < raw.len() && raw[i].1 != quote {
                    i += 1;
                }
            }
            ';' => {
                sections.push(&spec[start..raw[i].0]);
                start = raw[i].0 + 1;
            }
            _ => {}
        }
        i += 1;
    }
    sections.push(&spec[start..]);
    sections
}

/// Render a one/multi-section `;`-separated custom format spec for a boxed
/// value (`positive;negative;zero`), porting .NET `Number.ToStringFormat`
/// (`Number.Formatting.cs` `NumberToStringFormat`): each section is parsed
/// into `0`/`#` digit placeholders, the `.` decimal position, `,` group
/// separators and trailing `/1000` scaling commas (`(1234567).ToString("0,")`
/// = "1235", `(1234.5).ToString("#,#")` = "1,235"), and `%`/`‰` scaling.
/// The magnitude is rounded half away from zero to the section's precision
/// (`(1.25).ToString("0.0")` = "1.3"; a double first carries its
/// 15-significant-digit custom-format image, `DoublePrecisionCustomFormat`),
/// and a result that rounds to zero re-runs the zero section. With a single
/// section the `-` sign prints outside it; with a negative section the
/// section's literals carry the sign.
fn render_custom_format(
    spec: &str,
    is_negative: bool,
    is_zero: bool,
    magnitude: CustomMagnitude,
    culture: FmtCulture,
) -> String {
    let is_float = matches!(magnitude, CustomMagnitude::Float(_));
    let mut negative = is_negative;
    let mut digits: Vec<u8> = Vec::new();
    let mut scale: i32 = 0;
    if !is_zero {
        match magnitude {
            CustomMagnitude::Int(value) => {
                digits = value.to_string().into_bytes();
                scale = digits.len() as i32;
            }
            CustomMagnitude::Float(value) => {
                // `DoubleToNumber(value, DoublePrecisionCustomFormat = 15)`:
                // the custom formatter works from a 15-significant-digit
                // decimal image of the double and then rounds that image
                // (`(2.675).ToString("0.00")` = "2.68", "0.0" = "2.7").
                let sci = format!("{:.14e}", value);
                let (mantissa, exponent) = sci.split_once('e').unwrap_or((sci.as_str(), "0"));
                let raw: Vec<u8> = mantissa.bytes().filter(|b| *b != b'.').collect();
                let end = raw.iter().rposition(|b| *b != b'0').map_or(0, |i| i + 1);
                digits = raw[..end].to_vec();
                scale = exponent.parse::<i32>().unwrap_or(0) + 1;
            }
        }
    }
    let sections = split_custom_sections(spec);
    let find_section = |wanted: usize| -> usize {
        // .NET `FindSection`: an empty section behaves as if absent and falls
        // back to the positive section (`(0).ToString("a;b;;")` = "a").
        if wanted > 0 && wanted < sections.len() && !sections[wanted].is_empty() {
            wanted
        } else {
            0
        }
    };
    let mut section_index = if digits.is_empty() {
        find_section(2)
    } else if negative {
        find_section(1)
    } else {
        0
    };
    loop {
        let tokens = tokenize_custom_section(sections[section_index]);
        let mut digit_count: i32 = 0;
        let mut decimal_pos: i32 = -1;
        let mut first_zero: i32 = i32::MAX;
        let mut last_zero: i32 = 0;
        let mut thousand_pos: i32 = -1;
        let mut thousand_count: i32 = 0;
        let mut thousand_seps = false;
        let mut scale_adjust: i32 = 0;
        for &token in &tokens {
            match token {
                CustomToken::Hole('#') => digit_count += 1,
                CustomToken::Hole(_) => {
                    if first_zero == i32::MAX {
                        first_zero = digit_count;
                    }
                    digit_count += 1;
                    last_zero = digit_count;
                }
                CustomToken::Dot => {
                    if decimal_pos < 0 {
                        decimal_pos = digit_count;
                    }
                }
                CustomToken::Comma => {
                    if digit_count > 0 && decimal_pos < 0 {
                        if thousand_pos >= 0 {
                            if thousand_pos == digit_count {
                                thousand_count += 1;
                                continue;
                            }
                            thousand_seps = true;
                        }
                        thousand_pos = digit_count;
                        thousand_count = 1;
                    }
                }
                CustomToken::Percent('%') => scale_adjust += 2,
                CustomToken::Percent(_) => scale_adjust += 3,
                CustomToken::Literal(_) => {}
            }
        }
        if decimal_pos < 0 {
            decimal_pos = digit_count;
        }
        if thousand_pos >= 0 {
            if thousand_pos == decimal_pos {
                // Trailing commas right before the decimal position are
                // scaling operators: divide by 1000 per comma.
                scale_adjust -= thousand_count * 3;
            } else {
                thousand_seps = true;
            }
        }
        if !digits.is_empty() {
            scale += scale_adjust;
            let pos = scale + digit_count - decimal_pos;
            if round_custom_digits(&mut digits, &mut scale, pos) {
                if !is_float {
                    negative = false;
                }
                let zero_section = find_section(2);
                if zero_section != section_index {
                    section_index = zero_section;
                    continue;
                }
            }
        } else {
            if !is_float {
                negative = false;
            }
            scale = 0;
        }
        let first_digit = if first_zero < decimal_pos {
            decimal_pos - first_zero
        } else {
            0
        };
        let last_digit = if last_zero > decimal_pos {
            decimal_pos - last_zero
        } else {
            0
        };
        let mut dig_pos = scale.max(decimal_pos);
        let mut adjust = scale - decimal_pos;
        let mut group_positions: Vec<i32> = Vec::new();
        if thousand_seps {
            let total_digits = dig_pos + adjust.min(0);
            let num_digits = first_digit.max(total_digits);
            let mut group_size = 3;
            while num_digits > group_size {
                group_positions.push(group_size);
                group_size += 3;
            }
        }
        let mut thousands_sep_ctr: i32 = group_positions.len() as i32 - 1;
        let group_sep = group_separator(culture);
        let mut cur: usize = 0;
        let mut decimal_written = false;
        let mut out = String::new();
        // The automatic `-` applies only to the first section, and a zero
        // fallback of a multi-section spec with a non-empty negative section
        // prints without it (`(-0.0).ToString("0.0;x")` = "0.0").
        let sign_allowed = negative
            && section_index == 0
            && (sections.len() < 2 || sections[1].is_empty());
        if sign_allowed && scale != 0 {
            out.push('-');
        }
        for &token in &tokens {
            if adjust > 0 && matches!(token, CustomToken::Hole(_) | CustomToken::Dot) {
                while adjust > 0 {
                    let digit = if let Some(&d) = digits.get(cur) {
                        cur += 1;
                        d
                    } else {
                        b'0'
                    };
                    out.push(digit as char);
                    if thousand_seps
                        && dig_pos > 1
                        && thousands_sep_ctr >= 0
                        && dig_pos == group_positions[thousands_sep_ctr as usize] + 1
                    {
                        out.push(group_sep);
                        thousands_sep_ctr -= 1;
                    }
                    dig_pos -= 1;
                    adjust -= 1;
                }
            }
            match token {
                CustomToken::Hole(_) => {
                    let digit = if adjust < 0 {
                        adjust += 1;
                        if dig_pos <= first_digit {
                            Some(b'0')
                        } else {
                            None
                        }
                    } else if let Some(&d) = digits.get(cur) {
                        cur += 1;
                        Some(d)
                    } else if dig_pos > last_digit {
                        Some(b'0')
                    } else {
                        None
                    };
                    if let Some(d) = digit {
                        out.push(d as char);
                        if thousand_seps
                            && dig_pos > 1
                            && thousands_sep_ctr >= 0
                            && dig_pos == group_positions[thousands_sep_ctr as usize] + 1
                        {
                            out.push(group_sep);
                            thousands_sep_ctr -= 1;
                        }
                    }
                    dig_pos -= 1;
                }
                CustomToken::Dot => {
                    if dig_pos == 0
                        && !decimal_written
                        && (last_digit < 0
                            || (decimal_pos < digit_count && cur < digits.len()))
                    {
                        out.push(decimal_separator(culture));
                        decimal_written = true;
                    }
                }
                CustomToken::Comma => {}
                CustomToken::Percent(c) | CustomToken::Literal(c) => out.push(c),
            }
        }
        if sign_allowed && scale == 0 && !out.is_empty() {
            out.insert(0, '-');
        }
        return out;
    }
}

/// .NET `RoundNumber(ref number, pos, isCorrectlyRounded: false)` for the
/// custom numeric grammar: keep `pos` leading significant digits, round a next
/// digit `>= '5'` up (half away from zero — the custom-format rule, unlike the
/// ties-to-even standard specifiers), trim trailing zeros, and collapse an
/// all-zero result to the empty zero state (digits cleared, scale 0). Returns
/// true when the number became zero.
fn round_custom_digits(digits: &mut Vec<u8>, scale: &mut i32, pos: i32) -> bool {
    let mut i: usize = 0;
    while (i as i32) < pos && i < digits.len() {
        i += 1;
    }
    if i as i32 == pos && i < digits.len() && digits[i] >= b'5' {
        while i > 0 && digits[i - 1] == b'9' {
            i -= 1;
        }
        if i > 0 {
            digits[i - 1] += 1;
        } else {
            *scale += 1;
            digits[0] = b'1';
            i = 1;
        }
    } else {
        while i > 0 && digits[i - 1] == b'0' {
            i -= 1;
        }
    }
    if i == 0 {
        *scale = 0;
    }
    digits.truncate(i);
    i == 0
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
                    .unwrap_or_else(|| format_net_double(value));
            }
            return rendered();
        }
    }
    if let Some(special) = format_net_special(value, culture) {
        return special;
    }
    render_custom_format(
        spec,
        value.is_sign_negative(),
        value == 0.0,
        CustomMagnitude::Float(value.abs()),
        culture,
    )
}

#[cfg(test)]
mod w4_f28_tests {
    use super::{Substitution, format_net_values};

    /// The numeric-string helper the pre-typed tests were written against:
    /// parses each argument as a boxed `Int64`/`double` (`format_net_values`
    /// is the typed API; the public `format_net` treats its `&[String]`
    /// arguments as `System.String`, which ignores `:spec`).
    fn format_net(format: &str, args: &[String]) -> String {
        let values: Vec<Substitution> = args
            .iter()
            .map(|a| {
                if let Ok(i) = a.parse::<i64>() {
                    Substitution::Int(i)
                } else if let Ok(f) = a.parse::<f64>() {
                    Substitution::Float(f)
                } else {
                    Substitution::Text(a.clone())
                }
            })
            .collect();
        format_net_values(format, &values)
    }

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
        // The public `format_net` takes `System.String` arguments, which are
        // not `IFormattable` (`string.Format("{0:N0}", "1234")` = "1234");
        // the boxed-integer API (`format_net_values`) applies the spec.
        assert_eq!(super::format_net("{0:N0}", &["1234".into()]), "1234");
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
        assert_eq!(format_net_values("{0:0.0}", &[f(1.25)]), "1.3");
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

    /// The remaining .NET custom numeric rules (verified with `dotnet fsi`,
    /// .NET 11.0.1 en-US): integer digits never land in fractional holes
    /// (`(12).ToString("0.0")` = "12.0", `"000.00"` = "012.00"), custom
    /// rounding is half away from zero on the 15-significant-digit double
    /// image (`(1.25).ToString("0.0")` = "1.3", `(2.675).ToString("0.00")` =
    /// "2.68"), trailing commas scale by 1000 each (`(1234567).ToString("0,")`
    /// = "1235", `"0,,"` = "1", `"#,"` = "1235"), `,` is never a literal,
    /// a decimal point with no emitted fraction is dropped (`(5).ToString("0.")`
    /// = "5"), and a value that rounds to zero re-runs the zero section.
    #[test]
    fn custom_numeric_decimal_holes_scaling_commas_and_rounding_follow_dotnet() {
        use super::{format_net_values, Substitution};
        let i = |v: i64| Substitution::Int(v);
        let f = |v: f64| Substitution::Float(v);
        // c28509/c28510/c28511: integer holes left of '.', fractional right.
        assert_eq!(format_net_values("{0:0.0}", &[i(12)]), "12.0");
        assert_eq!(format_net_values("{0:000.00}", &[i(12)]), "012.00");
        assert_eq!(format_net_values("{0:0.0}", &[i(1234)]), "1234.0");
        assert_eq!(format_net_values("{0:0.##}", &[i(5)]), "5");
        assert_eq!(format_net_values("{0:0.}", &[i(5)]), "5");
        assert_eq!(format_net_values("{0:0.##x}", &[i(5)]), "5x");
        assert_eq!(format_net_values("{0:#.##}", &[f(0.5)]), ".5");
        // c28512/c28513: floats through the custom grammar and scaling commas.
        assert_eq!(format_net_values("{0:0.000}", &[f(5.25)]), "5.250");
        assert_eq!(format_net_values("{0:0.00}", &[f(2.675)]), "2.68");
        assert_eq!(format_net_values("{0:0.0}", &[f(2.675)]), "2.7");
        assert_eq!(format_net_values("{0:0.0}", &[f(5.55)]), "5.6");
        assert_eq!(format_net_values("{0:0.00}", &[f(0.125)]), "0.13");
        assert_eq!(format_net_values("{0:#,#}", &[f(1234.5)]), "1,235");
        // c28514/c28515: trailing commas are /1000 scaling, never literals.
        assert_eq!(format_net_values("{0:0,}", &[i(1234)]), "1");
        assert_eq!(format_net_values("{0:0,}", &[i(1234567)]), "1235");
        assert_eq!(format_net_values("{0:0,,}", &[i(1234567)]), "1");
        assert_eq!(format_net_values("{0:#,}", &[i(1234567)]), "1235");
        assert_eq!(format_net_values("{0:#,,}", &[i(1234567)]), "1");
        assert_eq!(format_net_values("{0:0,,}", &[i(0)]), "0");
        assert_eq!(format_net_values("{0:0,}", &[i(-1234)]), "-1");
        assert_eq!(format_net_values("{0:#,##0,,}", &[f(1234567.89)]), "1");
        assert_eq!(format_net_values("{0:#,##0,.##}", &[f(1234.5678)]), "1.23");
        assert_eq!(format_net_values("{0:0,,0}", &[i(1234567)]), "1,234,567");
        // Zero rounding re-runs the zero section; sign rules per section.
        assert_eq!(format_net_values("{0:0.00;(0.00);zero}", &[f(-0.004)]), "zero");
        assert_eq!(format_net_values("{0:0.00;(0.00)}", &[f(-0.004)]), "0.00");
        assert_eq!(format_net_values("{0:0.0}", &[f(-0.0)]), "-0.0");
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
        // Unicode 17 additions (U+11DB0 Tolong Siki, U+16EA0 Beria Erfe) are
        // not in the .NET runtime `\w` table (Unicode 16.0 on .NET 11.0.1, the
        // runtime used to verify), and a supplementary code point is a
        // surrogate pair, which the UTF-16 .NET regex `\w` never matches.
        assert!(VariableText::try_create("{A\u{11DB0}}").is_none());
        assert!(VariableText::try_create("{A\u{16EA0}}").is_none());
        assert!(VariableText::try_create("{A\u{1D400}}").is_none());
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

    /// `string.Format` ignores a `:spec` on a `System.String` argument (not
    /// `IFormattable`), while a boxed `int`/`double` applies it:
    /// `string.Format("{0:F2}", "2.5")` = "2.5", `"{0:D5}"` on a double keeps
    /// "5", and `Int32(-1)` prints the 32-bit `"FFFFFFFF"`.
    #[test]
    fn text_ignores_specs_and_typed_values_apply_them() {
        use super::format_net as public_format_net;
        assert_eq!(public_format_net("{0:F2}", &["2.5".into()]), "2.5");
        assert_eq!(public_format_net("{0:N0}", &["1234".into()]), "1234");
        assert_eq!(public_format_net("{0:+0;-#}", &["5".into()]), "5");
        assert_eq!(public_format_net("{0:D5}", &["5".into()]), "5");
        assert_eq!(
            format_net_values("{0:D5}", &[Substitution::Float(5.0)]),
            "5"
        );
        assert_eq!(
            format_net_values("{0:X}", &[Substitution::Int(-1)]),
            "FFFFFFFF"
        );
        assert_eq!(
            format_net_values("{0:+0;-#}", &[Substitution::Int(-3)]),
            "-3"
        );
        assert_eq!(
            format_net_values("{0:+0;-#}", &[Substitution::Text("5".into())]),
            "5"
        );
    }

    /// Int64 `G`/`G0` keeps the exact decimal digits and `G<n>` keeps the
    /// exact digits when they fit `n` significant digits; only a rounding
    /// `G<n>` falls to the scientific path (`long.MaxValue.ToString("G15")`
    /// = "9.22337203685478E+18", `".ToString("G")` = exact digits).
    #[test]
    fn general_on_integers_is_exact_until_rounding() {
        let max = Substitution::Int(9223372036854775807);
        assert_eq!(format_net_values("{0:G}", &[max.clone()]), "9223372036854775807");
        assert_eq!(format_net_values("{0:G0}", &[max.clone()]), "9223372036854775807");
        assert_eq!(
            format_net_values("{0:G15}", &[max]),
            "9.22337203685478E+18"
        );
        assert_eq!(
            format_net_values("{0:G}", &[Substitution::Int(1_000_000_000_000_000_000)]),
            "1000000000000000000"
        );
        assert_eq!(
            format_net_values(
                "{0:G17}",
                &[Substitution::Int(9007199254740993)]
            ),
            "9007199254740993"
        );
    }

    /// `string.Format` formats with `Thread.CurrentThread.CurrentCulture`,
    /// which `LanguageManager.SetLanguage` sets from the `GameCulture`
    /// (`LanguageManager.cs:97-98`): de-DE `.` group / `,` decimal and
    /// `"n %"`, fr-FR narrow NBSP group, ru-RU NBSP group and localized NaN,
    /// all cultures `∞` for infinity.
    #[test]
    fn numeric_formatting_follows_the_active_culture() {
        use super::set_active_culture;
        set_active_culture(super::FmtCulture::English);
        assert_eq!(
            format_net_values("{0:N2}", &[Substitution::Int(1234)]),
            "1,234.00"
        );
        assert_eq!(
            format_net_values("{0:P2}", &[Substitution::Float(0.29)]),
            "29.00%"
        );
        set_active_culture(super::FmtCulture::German);
        assert_eq!(
            format_net_values("{0:N2}", &[Substitution::Int(1234)]),
            "1.234,00"
        );
        assert_eq!(
            format_net_values("{0:P2}", &[Substitution::Float(0.29)]),
            "29,00 %"
        );
        assert_eq!(
            format_net_values("{0}", &[Substitution::Float(0.5)]),
            "0,5"
        );
        set_active_culture(super::FmtCulture::French);
        assert_eq!(
            format_net_values("{0:N2}", &[Substitution::Int(1234)]),
            "1\u{202F}234,00"
        );
        set_active_culture(super::FmtCulture::Russian);
        assert_eq!(
            format_net_values("{0:N2}", &[Substitution::Float(1234.5)]),
            "1\u{00A0}234,50"
        );
        assert_eq!(
            format_net_values("{0}", &[Substitution::Float(f64::NAN)]),
            "не\u{00A0}число"
        );
        assert_eq!(
            format_net_values("{0}", &[Substitution::Float(f64::INFINITY)]),
            "\u{221E}"
        );
        set_active_culture(super::FmtCulture::English);
    }

    /// A05-0126 — `Main.cs:11252` builds
    /// `NetworkText.FromKey(key, NPC.totalInvasionPoints)`; `FromKey` boxes the
    /// `float` and `ToString()` (`NetworkText.cs:37`) formats a Single on .NET
    /// Core as the shortest round-trippable string with the general rule and
    /// `nMaxDigits = max(DigitsCount, 9)` under the active culture.
    #[test]
    fn a05_0126_single_to_string_matches_dotnet_core_culture_and_general_rule() {
        use super::{format_net_single, set_active_culture};
        set_active_culture(super::FmtCulture::English);
        assert_eq!(format_net_single(687.5), "687.5");
        assert_eq!(format_net_single(0.1), "0.1");
        assert_eq!(format_net_single(1e8), "100000000");
        assert_eq!(format_net_single(1e9), "1E+09");
        assert_eq!(format_net_single(-60.0), "-60");
        set_active_culture(super::FmtCulture::Russian);
        assert_eq!(format_net_single(687.5), "687,5");
        assert_eq!(format_net_single(0.5), "0,5");
        assert_eq!(format_net_single(f32::NAN), "не\u{00A0}число");
        set_active_culture(super::FmtCulture::German);
        assert_eq!(format_net_single(123456.5), "123456,5");
        set_active_culture(super::FmtCulture::English);
    }

    /// A05-0179 / LocalizedText.cs:166-169: `string.Format` throws
    /// FormatException on a comma alignment with a missing/non-numeric width
    /// (`{0,}`, `{0,+5}`, `{0,D}`); the strict twin reports `None` and the
    /// non-strict path keeps the token.
    #[test]
    fn a05_0179_invalid_alignment_is_malformed() {
        use super::format_net_strict;
        assert_eq!(
            format_net_strict("{0,5}", &["42".into()]).as_deref(),
            Some("   42")
        );
        assert!(format_net_strict("{0,}", &["42".into()]).is_none());
        assert!(format_net_strict("{0,+5}", &["42".into()]).is_none());
        assert!(format_net_strict("{0,D}", &["42".into()]).is_none());
        assert_eq!(super::format_net("{0,+5}", &["42".into()]), "{0,+5}");
        assert_eq!(format_net_values("{0,}", &[Substitution::Int(42)]), "{0,}");
    }

    /// A05-0180: a boxed `-Infinity` formats as `-∞` for the standard
    /// `F`/`N`/`P` specifiers (the special symbol already carries the sign).
    #[test]
    fn a05_0180_negative_infinity_standard_specs_have_one_minus() {
        use super::set_active_culture;
        set_active_culture(super::FmtCulture::English);
        let neg = Substitution::Float(f64::NEG_INFINITY);
        for spec in ["{0:F2}", "{0:N2}", "{0:P2}", "{0:E2}", "{0:G}", "{0}"] {
            assert_eq!(
                format_net_values(spec, &[neg.clone()]),
                "-\u{221E}",
                "{spec}"
            );
        }
        assert_eq!(
            format_net_values("{0:F2}", &[Substitution::Float(f64::INFINITY)]),
            "\u{221E}"
        );
        assert_eq!(
            format_net_values("{0:F2}", &[Substitution::Float(f64::NAN)]),
            "NaN"
        );
        set_active_culture(super::FmtCulture::English);
    }

    /// A05-0181 / LocalizedText.cs:166-169: .NET scans `;` section
    /// separators outside `\c` escapes and `'...'`/`"..."` literals, so an
    /// escaped/quoted `;` is a literal, not a section break.
    #[test]
    fn a05_0181_custom_sections_ignore_escaped_and_quoted_semicolons() {
        let i = |v: i64| Substitution::Int(v);
        assert_eq!(format_net_values("{0:0\\;0}", &[i(5)]), "0;5");
        assert_eq!(format_net_values("{0:0';'0}", &[i(5)]), "0;5");
        assert_eq!(format_net_values("{0:0\"a;b\"}", &[i(5)]), "5a;b");
        // Unescaped `;` still separates the positive/negative sections.
        assert_eq!(format_net_values("{0:+0;-#}", &[i(-3)]), "-3");
    }

    /// A05-0182: the .NET `\w` BMP range table has no duplicate entries and
    /// stays strictly sorted (487 unique ranges).
    #[test]
    fn a05_0182_net_word_ranges_are_unique_and_sorted() {
        use super::{is_net_word_char, NET_WORD_RANGES};
        assert_eq!(NET_WORD_RANGES.len(), 487);
        assert!(NET_WORD_RANGES.windows(2).all(|w| w[0].1 < w[1].0));
        assert!(is_net_word_char('\u{1B42}'));
        assert!(is_net_word_char('\u{AA35}'));
        assert!(is_net_word_char('\u{AA36}'));
    }

    /// C0645: alignment/precision are Int32-bounded and practically capped;
    /// huge values are malformed, never a multi-GB allocation.
    #[test]
    fn a5_c0645_format_width_and_precision_are_bounded() {
        use super::{format_net_strict, format_net_values};
        assert!(format_net_strict("{0,2147483648}", &["42".into()]).is_none());
        assert!(format_net_strict("{0,-2147483648}", &["42".into()]).is_none());
        assert!(format_net_strict("{0,999999999999999999999}", &["42".into()]).is_none());
        assert_eq!(format_net_strict("{0,5}", &["42".into()]).as_deref(), Some("   42"));
        assert_eq!(format_net_strict("{0,-5}", &["42".into()]).as_deref(), Some("42   "));
        // Huge precision on typed numeric arguments: literal token, no OOM.
        assert_eq!(
            format_net_values("{0:F999999999999}", &[Substitution::Int(5)]),
            "{0:F999999999999}"
        );
        assert_eq!(
            format_net_values("{0:F999999999999}", &[Substitution::Float(5.0)]),
            "{0:F999999999999}"
        );
        assert_eq!(format_net_values("{0:F2}", &[Substitution::Float(5.0)]), "5.00");
        // `Text` is not IFormattable: the spec is ignored, as in C#.
        assert_eq!(
            format_net_values("{0:F999999999999}", &[Substitution::Text("x".into())]),
            "x"
        );
    }

    /// C0646: a specifier requires `:`; `{0abc}` / `{0 5}` / `{0:{{}}}`
    /// are malformed (FormatException in .NET), not literal specs.
    #[test]
    fn a5_c0646_spec_requires_colon_and_rejects_braces() {
        use super::{format_net_strict, format_net_values};
        assert!(format_net_strict("{0abc}", &["x".into()]).is_none());
        assert!(format_net_strict("{0 5}", &["x".into()]).is_none());
        assert!(format_net_strict("{0:{{}}}", &["x".into()]).is_none());
        assert!(format_net_strict("{0:F2", &["x".into()]).is_none());
        // Whitespace only up to `}` stays valid, and `:spec` still works.
        assert_eq!(format_net_strict("{0 }", &["x".into()]).as_deref(), Some("x"));
        assert_eq!(format_net_strict("{0,5}", &["42".into()]).as_deref(), Some("   42"));
        assert_eq!(format_net_values("{0:0.0}", &[Substitution::Int(5)]), "5.0");
        assert_eq!(format_net_strict("{0:abc}", &["x".into()]).as_deref(), Some("x"));
    }

    /// C1087: .NET rejects whitespace between the alignment's `-` sign and
    /// the width (`string.Format("{0,- 5}", 42)` throws FormatException),
    /// while whitespace around the index/alignment tokens (`{0 ,5}`,
    /// `{0, -5}`, `{0,5 }`, `{0 :5}`) stays valid.
    #[test]
    fn a5_c1087_alignment_rejects_whitespace_after_minus() {
        use super::format_net_strict;
        for bad in ["{0,- 5}", "{0, - 5}", "{0,-  5}", "{0,- }"] {
            assert!(
                format_net_strict(bad, &["42".into()]).is_none(),
                "{bad} must be malformed"
            );
        }
        assert_eq!(
            format_net_strict("{0, -5}", &["42".into()]).as_deref(),
            Some("42   ")
        );
        assert_eq!(
            format_net_strict("{0,5 }", &["42".into()]).as_deref(),
            Some("   42")
        );
        assert_eq!(
            format_net_strict("{0 ,5}", &["42".into()]).as_deref(),
            Some("   42")
        );
        assert_eq!(
            format_net_strict("{0 :5}", &["x".into()]).as_deref(),
            Some("x")
        );
    }
}

/// True for a .NET regex `\w` character: the default (non-ECMAScript) class
/// `[\p{Ll}\p{Lu}\p{Lt}\p{Lm}\p{Lo}\p{Mn}\p{Nd}\p{Pc}]` used by
/// `VariableText.cs:29` and `LanguageManager.cs:161`. .NET `Regex` matches
/// single UTF-16 code units, so a supplementary code point (a surrogate pair)
/// is never `\w` in the C# regex.
pub(super) fn is_net_word_char(c: char) -> bool {
    let cp = c as u32;
    if cp > 0xFFFF {
        return false;
    }
    let i = NET_WORD_RANGES.partition_point(|&(_, hi)| hi < cp);
    NET_WORD_RANGES.get(i).is_some_and(|&(lo, _)| cp >= lo)
}

/// Sorted inclusive BMP code-point ranges of the .NET `\w` categories (`Ll`,
/// `Lu`, `Lt`, `Lm`, `Lo`, `Mn`, `Nd`, `Pc`), generated from the .NET runtime's
/// Unicode 16.0 data (the `CharUnicodeInfo` / `Regex` `\w` tables of .NET
/// 9/10/11, verified against `Regex.Matches(s, "\w")` on .NET 11.0.1: e.g.
/// U+11DB0 / U+16EA0 from Unicode 17 are not word chars).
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
    (0x0889, 0x088E), (0x0897, 0x08E1), (0x08E3, 0x0902), (0x0904, 0x093A),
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
    (0x0C4A, 0x0C4D), (0x0C55, 0x0C56), (0x0C58, 0x0C5A), (0x0C5D, 0x0C5D),
    (0x0C60, 0x0C63), (0x0C66, 0x0C6F), (0x0C80, 0x0C81), (0x0C85, 0x0C8C),
    (0x0C8E, 0x0C90), (0x0C92, 0x0CA8), (0x0CAA, 0x0CB3), (0x0CB5, 0x0CB9),
    (0x0CBC, 0x0CBD), (0x0CBF, 0x0CBF), (0x0CC6, 0x0CC6), (0x0CCC, 0x0CCD),
    (0x0CDD, 0x0CDE), (0x0CE0, 0x0CE3), (0x0CE6, 0x0CEF), (0x0CF1, 0x0CF2),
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
    (0x1AA7, 0x1AA7), (0x1AB0, 0x1ABD), (0x1ABF, 0x1ACE), (0x1B00, 0x1B03),
    (0x1B05, 0x1B34), (0x1B36, 0x1B3A), (0x1B3C, 0x1B3C), (0x1B42, 0x1B42),
    (0x1B45, 0x1B4C), (0x1B50, 0x1B59), (0x1B6B, 0x1B73),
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
    (0xA6F0, 0xA6F1), (0xA717, 0xA71F), (0xA722, 0xA788), (0xA78B, 0xA7CD),
    (0xA7D0, 0xA7D1), (0xA7D3, 0xA7D3), (0xA7D5, 0xA7DC), (0xA7F2, 0xA822),
    (0xA825, 0xA826), (0xA82C, 0xA82C), (0xA840, 0xA873), (0xA882, 0xA8B3),
    (0xA8C4, 0xA8C5), (0xA8D0, 0xA8D9), (0xA8E0, 0xA8F7), (0xA8FB, 0xA8FB),
    (0xA8FD, 0xA92D), (0xA930, 0xA951), (0xA960, 0xA97C), (0xA980, 0xA982),
    (0xA984, 0xA9B3), (0xA9B6, 0xA9B9), (0xA9BC, 0xA9BD), (0xA9CF, 0xA9D9),
    (0xA9E0, 0xA9FE), (0xAA00, 0xAA2E), (0xAA31, 0xAA32), (0xAA35, 0xAA36),
    (0xAA40, 0xAA4C), (0xAA50, 0xAA59), (0xAA60, 0xAA76),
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
    (0xFFDA, 0xFFDC),
];
