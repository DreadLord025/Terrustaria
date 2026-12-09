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
            // (`VariableText.cs:108`): .NET Framework `G15`, not Rust's
            // shortest-round-trip `Display`.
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
    /// `VariableText.TryCreate`, with the same `{(?!?)?([a-zA-Z][\w\.]*)}` shape.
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

    /// `VariableText.CheckConditionsAndLoadArgs` (`VariableText.cs:73-94`):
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

    /// `VariableText.ConditionsMet` (`VariableText.cs:96-99`): the same
    /// check `TryFormat` runs — conditions AND non-null variables.
    pub(super) fn conditions_met(&self, lookup: &dyn Fn(&str) -> Option<Substitution>) -> bool {
        let mut args = Vec::with_capacity(self.variables.len());
        self.check_conditions_and_load_args(lookup, &mut args)
    }

    /// `VariableText.TryFormat` (`VariableText.cs:101-112`): `None` when a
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
        if c.is_ascii_alphanumeric() || *c == '_' || *c == '.' {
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
/// `{0}`, `{0:spec}`, and the `{{` / `}}` escapes. A spec is either the .NET
/// standard numeric formatter the substitutions can reach (`D`, `F`, `N`, `G`,
/// `E`, `P`, `X`, invariant `.`/`,` separators — the default English culture,
/// while the C# uses the thread culture `LanguageManager.cs:95` sets) or the
/// custom positive;negative;zero grammar Terraria's tooltip rows use
/// (`{0:+0;-#}`, `CommonItemTooltip.PrefixArmorPenetration`/`PrefixTagDamage`).
/// Any other spec keeps the argument unchanged instead of throwing
/// `FormatException`. Decimal rounding is Rust's (ties to even); .NET rounds
/// half away from zero, so only an exact-tie input can differ.
///
/// An out-of-range index keeps the original token instead of throwing
/// `FormatException`, so a malformed language file cannot crash the renderer.
pub fn format_net(format: &str, args: &[String]) -> String {
    let chars: Vec<char> = format.chars().collect();
    let mut out = String::with_capacity(format.len());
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
                    out.push('{');
                    i += 1;
                    continue;
                }
                // Collect an optional format specifier.
                let spec_start = if chars.get(j) == Some(&':') { j + 1 } else { j };
                while let Some(c) = chars.get(j) {
                    if *c == '}' {
                        break;
                    }
                    j += 1;
                }
                if chars.get(j) != Some(&'}') {
                    out.push('{');
                    i += 1;
                    continue;
                }
                let spec: String = chars[spec_start..j].iter().collect();
                match digits.parse::<usize>().ok().and_then(|n| args.get(n)) {
                    Some(a) => out.push_str(&apply_format_spec(a, &spec)),
                    None => out.extend(chars[i..=j].iter()),
                }
                i = j + 1;
            }
            '}' if chars.get(i + 1) == Some(&'}') => {
                out.push('}');
                i += 2;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

/// .NET Framework `double.ToString()` (`G15`): 15 significant digits with
/// trailing zeros dropped, fixed-point while the decimal exponent is in
/// `-4..15` and scientific (`1.5E+15`, minimum two exponent digits) outside
/// it. `NaN`/`Infinity` use the en-US symbols. No culture parameter exists
/// here, so the separator is `.` (documented deviation from
/// `string.Format`'s thread culture).
fn format_net_double(value: f64) -> String {
    format_net_general(value, 15)
}

/// The en-US `PositiveInfinitySymbol`/`NaN` text .NET prints for special
/// doubles; `None` for finite values.
fn format_net_special(value: f64) -> Option<&'static str> {
    if value.is_nan() {
        Some("NaN")
    } else if value == f64::INFINITY {
        Some("Infinity")
    } else if value == f64::NEG_INFINITY {
        Some("-Infinity")
    } else {
        None
    }
}

/// `value.ToString("G<precision>")`: the general specifier's fixed/scientific
/// switch (exponent `< -4` or `>= precision` is scientific).
fn format_net_general(value: f64, precision: usize) -> String {
    if let Some(special) = format_net_special(value) {
        return special.to_string();
    }
    if value == 0.0 {
        return "0".to_string();
    }
    let precision = precision.clamp(1, 17);
    let negative = value.is_sign_negative();
    let abs = value.abs();
    let sci = format!("{:.*e}", precision - 1, abs);
    let (mantissa, exponent) = sci.split_once('e').unwrap_or((sci.as_str(), "0"));
    let mut exponent: i32 = exponent.parse().unwrap_or(0);
    let mut digits: String = mantissa.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() > precision {
        // The rounded mantissa carried into a second integer digit.
        digits.truncate(precision);
        exponent += 1;
    }
    let digits = digits.trim_end_matches('0');
    let digits = if digits.is_empty() { "0" } else { digits };
    let mut out = String::new();
    if negative {
        out.push('-');
    }
    if exponent < -4 || exponent >= precision as i32 {
        out.push_str(&digits[..1]);
        if digits.len() > 1 {
            out.push('.');
            out.push_str(&digits[1..]);
        }
        out.push('E');
        out.push(if exponent < 0 { '-' } else { '+' });
        let magnitude = exponent.unsigned_abs();
        if magnitude < 10 {
            out.push('0');
        }
        out.push_str(&magnitude.to_string());
    } else if exponent < 0 {
        out.push_str("0.");
        for _ in 0..(-exponent - 1) {
            out.push('0');
        }
        out.push_str(digits);
    } else {
        let int_len = exponent as usize + 1;
        if digits.len() <= int_len {
            out.push_str(digits);
            for _ in digits.len()..int_len {
                out.push('0');
            }
        } else {
            out.push_str(&digits[..int_len]);
            out.push('.');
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

/// Invariant `NumberGroupSeparator`: `,` before every third integer digit.
fn group_digits(digits: &str) -> String {
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// A non-negative finite value with exactly `precision` decimals (the `F`/`N`
/// body). Rust rounds ties to even; .NET rounds half away from zero — a
/// tie-only difference the shipped rows never reach.
fn format_fixed_magnitude(value: f64, precision: usize, group: bool) -> String {
    let fixed = format!("{:.*}", precision, value);
    let (int_digits, frac_digits) = match fixed.split_once('.') {
        Some((int_digits, frac_digits)) => (int_digits, frac_digits),
        None => (fixed.as_str(), ""),
    };
    let mut out = String::new();
    if group {
        out.push_str(&group_digits(int_digits));
    } else {
        out.push_str(int_digits);
    }
    if precision > 0 {
        out.push('.');
        out.push_str(frac_digits);
        for _ in frac_digits.len()..precision {
            out.push('0');
        }
    }
    out
}

/// `value.ToString("N<precision>")` / `"F<precision>"` on a rendered argument.
fn format_net_number(arg: &str, precision: usize, group: bool) -> Option<String> {
    let (negative, body) = split_sign(arg);
    if let Ok(int) = body.parse::<u64>() {
        let digits = int.to_string();
        let mut out = String::with_capacity(digits.len() + precision + 1);
        if negative {
            out.push('-');
        }
        if group {
            out.push_str(&group_digits(&digits));
        } else {
            out.push_str(&digits);
        }
        if precision > 0 {
            out.push('.');
            for _ in 0..precision {
                out.push('0');
            }
        }
        return Some(out);
    }
    let value: f64 = body.parse().ok()?;
    if let Some(special) = format_net_special(value) {
        return Some(if negative && !value.is_nan() {
            format!("-{special}")
        } else {
            special.to_string()
        });
    }
    let mut out = String::new();
    if negative {
        out.push('-');
    }
    out.push_str(&format_fixed_magnitude(value, precision, group));
    Some(out)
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

/// `value.ToString("X<precision>")`: two's-complement hex of the 64-bit value.
fn format_hex(value: i64, precision: usize, upper: bool) -> String {
    let digits = if upper {
        format!("{:X}", value as u64)
    } else {
        format!("{:x}", value as u64)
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
fn format_exponential(value: f64, precision: usize, upper: bool) -> String {
    if let Some(special) = format_net_special(value) {
        return special.to_string();
    }
    let sci = format!("{:.*e}", precision, value.abs());
    let (mantissa, exponent) = sci.split_once('e').unwrap_or((sci.as_str(), "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let mut out = String::new();
    if value.is_sign_negative() && value != 0.0 {
        out.push('-');
    }
    out.push_str(mantissa);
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

/// `value.ToString("P<precision>")`: percent scale, grouped `N` body, `%`
/// appended (en-US `PercentPositivePattern` 1).
fn format_net_percent(arg: &str, precision: usize) -> Option<String> {
    let (negative, body) = split_sign(arg);
    if let Ok(int) = body.parse::<u64>() {
        // Integral arguments scale exactly (like .NET's Int64 `P`:
        // `long.MaxValue.ToString("P0")` has no double rounding).
        let digits = (u128::from(int) * 100).to_string();
        let mut out = String::new();
        if negative {
            out.push('-');
        }
        out.push_str(&group_digits(&digits));
        if precision > 0 {
            out.push('.');
            for _ in 0..precision {
                out.push('0');
            }
        }
        out.push('%');
        return Some(out);
    }
    let value: f64 = body.parse().ok()?;
    if let Some(special) = format_net_special(value) {
        return Some(if negative && !value.is_nan() {
            format!("-{special}")
        } else {
            special.to_string()
        });
    }
    let mut out = String::new();
    if negative {
        out.push('-');
    }
    out.push_str(&format_fixed_magnitude(value * 100.0, precision, true));
    out.push('%');
    Some(out)
}

/// One .NET standard numeric specifier (`[DdFfNnGgEePpXx][precision]`) applied
/// to the rendered argument. `None` when the specifier does not fit the value
/// (the caller then leaves the argument unchanged).
fn apply_standard_spec(arg: &str, spec: &str) -> Option<String> {
    let mut chars = spec.chars();
    let code = chars.next()?;
    let rest: String = chars.collect();
    let precision = if rest.is_empty() {
        None
    } else {
        Some(rest.parse::<usize>().ok()?)
    };
    match code {
        'D' | 'd' => {
            let value: i64 = arg.parse().ok()?;
            Some(format_decimal_int(value, precision.unwrap_or(0)))
        }
        'X' => {
            let value: i64 = arg.parse().ok()?;
            Some(format_hex(value, precision.unwrap_or(0), true))
        }
        'x' => {
            let value: i64 = arg.parse().ok()?;
            Some(format_hex(value, precision.unwrap_or(0), false))
        }
        'N' | 'n' => format_net_number(arg, precision.unwrap_or(2), true),
        'F' | 'f' => format_net_number(arg, precision.unwrap_or(2), false),
        'E' | 'e' => {
            let value: f64 = arg.parse().ok()?;
            Some(format_exponential(
                value,
                precision.unwrap_or(6),
                code.is_ascii_uppercase(),
            ))
        }
        'G' | 'g' => {
            // .NET formats `G` through the same general rule as a double
            // (even for an integral argument: `long.MaxValue.ToString("G15")`
            // is `9.22337203685478E+18`).
            let value: f64 = arg.parse().ok()?;
            Some(format_net_general(value, precision.unwrap_or(15)))
        }
        'P' | 'p' => format_net_percent(arg, precision.unwrap_or(2)),
        _ => None,
    }
}

/// The `{0:spec}` formatter. A single-section standard specifier
/// (`D`/`N`/`F`/`G`/`E`/`P`/`X` plus an optional precision) is delegated to
/// [`apply_standard_spec`]; everything else is the custom grammar .NET's
/// `int.ToString(specifier)` runs for the tooltip's `{0:+0;-#}` rows
/// (`CommonItemTooltip.PrefixArmorPenetration` / `PrefixTagDamage`,
/// `Main.cs:21141`/`:21148`): up to three `;`-separated sections
/// (positive;negative;zero), each a literal run with `0` mandatory digit holes
/// and `#` optional-digit holes, filled right-to-left. With one section the
/// sign prints outside it; with a negative section the magnitude prints
/// WITHOUT the sign (the section's literals carry it). A non-numeric argument
/// or an unrecognised spec passes through unchanged (the port's defensive
/// stand-in for C#'s `FormatException`).
fn apply_format_spec(arg: &str, spec: &str) -> String {
    if spec.is_empty() {
        return arg.to_string();
    }
    // Custom numeric format vs standard specifier (.NET's rule): a
    // multi-section spec is always custom; a single-section spec is standard
    // when it is one alphabetic char optionally followed by digits (N0, D5,
    // F2) and is handled for integral and floating arguments alike.
    let multi_section = spec.contains(';');
    if !multi_section {
        let mut chars = spec.chars();
        if let Some(first) = chars.next() {
            if first.is_ascii_alphabetic() && chars.all(|c| c.is_ascii_digit()) {
                return apply_standard_spec(arg, spec).unwrap_or_else(|| arg.to_string());
            }
        }
    }
    // The custom section grammar below is integral-only; a float argument or
    // an unrecognised spec keeps the rendered text.
    let Ok(value) = arg.parse::<i64>() else {
        return arg.to_string();
    };
    if !spec.contains(['0', '#']) && !multi_section {
        return arg.to_string();
    }
    let sections: Vec<&str> = spec.split(';').collect();
    let (section, magnitude, sign) = if sections.len() >= 2 {
        if value > 0 {
            (sections[0], value as u64, "")
        } else if value < 0 {
            (sections[1], value.unsigned_abs(), "")
        } else {
            // .NET: an empty third section prints nothing; a missing one
            // reuses the positive section.
            (sections.get(2).copied().unwrap_or(sections[0]), 0u64, "")
        }
    } else if value < 0 {
        (sections[0], value.unsigned_abs(), "-")
    } else {
        (sections[0], value as u64, "")
    };
    let sec: Vec<char> = section.chars().collect();
    let holes: Vec<usize> = sec
        .iter()
        .enumerate()
        .filter(|(_, c)| matches!(c, '0' | '#'))
        .map(|(i, _)| i)
        .collect();
    if holes.is_empty() {
        return format!("{sign}{section}");
    }
    let digits = magnitude.to_string();
    // Fill the holes right-to-left; a '0' hole past the digit run's left edge
    // pads a zero, a '#' hole stays empty. Digits LEFT of the leftmost hole
    // prepend before it (.NET's custom-format overflow rule: "0" on 123 is
    // "123", not "3").
    let mut fill: Vec<Option<char>> = vec![None; holes.len()];
    let mut di = digits.len();
    for k in (0..holes.len()).rev() {
        if di > 0 {
            di -= 1;
            fill[k] = Some(digits.as_bytes()[di] as char);
        } else if sec[holes[k]] == '0' {
            fill[k] = Some('0');
        }
    }
    let overflow = &digits[..di];
    let mut rendered = String::new();
    let mut k = 0usize;
    let mut overflow_done = false;
    for (i, c) in sec.iter().enumerate() {
        match c {
            '0' | '#' => {
                if !overflow_done && i == holes[0] {
                    rendered.push_str(overflow);
                    overflow_done = true;
                }
                if let Some(d) = fill[k] {
                    rendered.push(d);
                }
                k += 1;
            }
            literal => rendered.push(*literal),
        }
    }
    format!("{sign}{rendered}")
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
        // specifier (`LocalizedText.cs:166-169`, `VariableText.cs:108`), so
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
}
