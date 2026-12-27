//! The JSON resource-file loader: `LanguageManager.LoadLanguageFromFileTextJson`, the
//! trailing-comma shim for the Newtonsoft-flavoured JSON and the `{$(Category.Key)}`
//! copy commands.

use std::collections::HashMap;

use anyhow::{Context, Result};

use super::format::{format_net_double_invariant, is_net_word_char};
use super::{GameCulture, LanguageManager, LocalizedText};

impl LanguageManager {
    /// `LanguageManager.LoadLanguageFromFileTextJson`. Returns an error where
    /// Newtonsoft would throw (captured by the caller).
    pub fn load_language_from_file_text_json(
        &mut self,
        file_text: &str,
        can_create_categories: bool,
    ) -> Result<()> {
        let parsed: serde_json::Value = serde_json::from_str(&normalize_newtonsoft_json(file_text))
            .context("localization json")?;
        let categories = parsed.as_object().context("localization root object")?;
        // `LanguageManager.cs:287` deserializes the whole file into
        // `Dictionary<string, Dictionary<string, string>>` before the loop: a
        // non-object category or a leaf object/array throws
        // `JsonSerializationException` there, before any `UpdateTextValue`.
        // Validate the whole document up front so a bad entry cannot leave the
        // earlier entries of the file partially applied.
        for (category, entries) in categories {
            match entries.as_object() {
                Some(entries) => {
                    for (name, value) in entries {
                        if value.is_object() || value.is_array() {
                            anyhow::bail!(
                                "localization value {category}.{name} is not a string"
                            );
                        }
                    }
                }
                // A JSON null category becomes a null dictionary in C# and fails
                // when the loop reaches it (after earlier categories applied), so
                // the apply loop below keeps handling it at that point.
                None if entries.is_null() => {}
                None => anyhow::bail!("localization category '{category}' is not an object"),
            }
        }
        for (category, entries) in categories {
            let entries = entries
                .as_object()
                .with_context(|| format!("localization category '{category}' is not an object"))?;
            for (name, value) in entries {
                // `LanguageManager.cs:287` deserializes into
                // `Dictionary<string, Dictionary<string, string>>`: Newtonsoft's
                // `CreateValueInternal` routes Integer/Float/Boolean tokens through
                // `EnsureType` -> `Convert.ChangeType(value, typeof(string),
                // CultureInfo.InvariantCulture)`, so `42` -> "42", `1.5` -> "1.5"
                // (double `ToString()`), `true` -> "True". A JSON null becomes a
                // null string and `LocalizedText.SetValue` throws
                // `ArgumentNullException` (`LocalizedText.cs:55-58`) — except for a
                // `$` variation key, which `UpdateTextValue` (`:308-313`) sends to
                // `AddVariant` before `SetValue`; objects and arrays throw
                // `JsonSerializationException` — both still fail.
                let key = format!("{category}.{name}");
                let value: String = match value {
                    serde_json::Value::String(s) => s.clone(),
                    serde_json::Value::Number(n) => number_to_net_string(n),
                    serde_json::Value::Bool(b) => {
                        if *b {
                            "True".to_string()
                        } else {
                            "False".to_string()
                        }
                    }
                    // A `$` variation key reaches `AddVariant` before
                    // `LocalizedText.SetValue` (`LanguageManager.cs:308-313`), and the
                    // variation dictionary accepts the null string, so a null
                    // variation value loads; it is stored as empty text.
                    serde_json::Value::Null if key.contains('$') => String::new(),
                    _ => anyhow::bail!("localization value {category}.{name} is not a string"),
                };
                if !self.update_text_value(&key, &value) && can_create_categories {
                    let english = self.active_culture == Some(GameCulture::DEFAULT);
                    self.insert_text(
                        key.clone(),
                        LocalizedText::new(&key, value.as_str(), english),
                    );
                    self.category_grouped_keys
                        .entry(category.clone())
                        .or_default()
                        .push(name.clone());
                }
            }
        }
        Ok(())
    }
}

/// Newtonsoft's `Convert.ChangeType(number, typeof(string), InvariantCulture)`
/// (`LanguageManager.cs:287`): integers print their exact digits; Float tokens
/// parse as `double` (`FloatParseHandling.Double`, the default), printed by the
/// .NET Core shortest round-trip `double.ToString()`.
fn number_to_net_string(n: &serde_json::Number) -> String {
    if let Some(i) = n.as_i64() {
        return i.to_string();
    }
    if let Some(u) = n.as_u64() {
        return u.to_string();
    }
    match n.as_f64() {
        Some(f) => format_net_double_invariant(f),
        None => n.to_string(),
    }
}

/// The shipped resources are read by Newtonsoft's `JsonTextReader`
/// (`LanguageManager.cs:287`), which accepts trailing commas, `//`/`/* */` comments,
/// single-quoted strings and unquoted property names; `serde_json` accepts none of
/// them. Rewrite those tokens to strict JSON so the game's own files (and any
/// Newtonsoft-valid content file) parse unchanged.
fn normalize_newtonsoft_json(json: &str) -> String {
    strip_trailing_commas(&normalize_newtonsoft_tokens(json))
}

/// Strip JS comments outside strings, requote `'...'` strings to `"..."` and quote
/// unquoted object property names — the Newtonsoft `JsonTextReader` tolerances that
/// `serde_json` rejects.
fn normalize_newtonsoft_tokens(json: &str) -> String {
    let chars: Vec<char> = json.chars().collect();
    let mut out = String::with_capacity(json.len());
    let mut in_string: Option<char> = None;
    let mut escaped = false;
    let mut containers: Vec<char> = Vec::new();
    let mut expect_property = false;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if let Some(quote) = in_string {
            if escaped {
                escaped = false;
                // Newtonsoft accepts `\'` in either quote style; emit a bare `'`.
                if c == '\'' {
                    out.push('\'');
                } else {
                    out.push('\\');
                    out.push(c);
                }
            } else if c == '\\' {
                escaped = true;
            } else if c == quote {
                out.push('"');
                in_string = None;
            } else if quote == '\'' && c == '"' {
                // A raw `"` inside a `'...'` string must be escaped in JSON output.
                out.push('\\');
                out.push('"');
            } else {
                out.push(c);
            }
            i += 1;
            continue;
        }
        if c == '/' && chars.get(i + 1) == Some(&'/') {
            i += 2;
            while i < chars.len() && chars[i] != '\n' && chars[i] != '\r' {
                i += 1;
            }
            out.push(' ');
            continue;
        }
        if c == '/' && chars.get(i + 1) == Some(&'*') {
            i += 2;
            while i < chars.len() && !(chars[i] == '*' && chars.get(i + 1) == Some(&'/')) {
                i += 1;
            }
            i = (i + 2).min(chars.len());
            out.push(' ');
            continue;
        }
        if c == '"' || c == '\'' {
            in_string = Some(c);
            out.push('"');
            i += 1;
            continue;
        }
        if expect_property
            && !c.is_whitespace()
            && !matches!(c, ':' | '{' | '}' | '[' | ']' | ',')
        {
            let start = i;
            while i < chars.len() {
                let ch = chars[i];
                if ch.is_whitespace()
                    || matches!(ch, ':' | '{' | '}' | '[' | ']' | ',' | '"' | '\'' | '/')
                {
                    break;
                }
                i += 1;
            }
            out.push('"');
            out.extend(&chars[start..i]);
            out.push('"');
            expect_property = false;
            continue;
        }
        match c {
            '{' => {
                containers.push('{');
                expect_property = true;
            }
            '[' => {
                containers.push('[');
                expect_property = false;
            }
            '}' | ']' => {
                containers.pop();
                expect_property = false;
            }
            ',' => expect_property = containers.last() == Some(&'{'),
            ':' => expect_property = false,
            _ => {}
        }
        out.push(c);
        i += 1;
    }
    out
}

/// The shipped resources are read by Newtonsoft, which accepts a trailing comma before a
/// closing brace/bracket; `serde_json` does not. Remove those commas (outside string
/// literals) so the game's own files parse unchanged.
fn strip_trailing_commas(json: &str) -> String {
    let chars: Vec<char> = json.chars().collect();
    let mut out = String::with_capacity(json.len());
    let mut in_string = false;
    let mut escaped = false;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if in_string {
            out.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
            i += 1;
            continue;
        }
        if c == '"' {
            in_string = true;
            out.push(c);
            i += 1;
        } else if c == ',' {
            let mut j = i + 1;
            while j < chars.len() && chars[j].is_whitespace() {
                j += 1;
            }
            if j < chars.len() && (chars[j] == '}' || chars[j] == ']') {
                i += 1; // drop the trailing comma
            } else {
                out.push(c);
                i += 1;
            }
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

/// `LanguageManager`'s `{\$(\w+\.\w+)}` replacement, driven by the localized table.
pub(super) fn expand_copy_commands(text: &str, texts: &HashMap<String, LocalizedText>) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '{' && chars.get(i + 1) == Some(&'$') {
            if let Some((key, next)) = parse_copy_command(&chars, i) {
                match texts.get(&key) {
                    Some(text) => out.push_str(text.unformatted_value()),
                    None => out.push_str(&key),
                }
                i = next;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// Matches `{\$(\w+\.\w+)}` at `chars[start]`: the .NET Unicode `\w` class
/// (`LanguageManager.cs:161`), shared with `VariableText`'s substitution regex.
fn parse_copy_command(chars: &[char], start: usize) -> Option<(String, usize)> {
    let mut j = start + 2; // skip `{` and `$`
    let mut key = String::new();
    let mut seen_dot = false;
    while let Some(c) = chars.get(j) {
        if is_net_word_char(*c) {
            key.push(*c);
            j += 1;
        } else if *c == '.' && !seen_dot {
            seen_dot = true;
            key.push('.');
            j += 1;
        } else {
            break;
        }
    }
    // `\w+\.\w+` requires at least one word char on each side of the dot.
    if !seen_dot || key.ends_with('.') || key.starts_with('.') || chars.get(j) != Some(&'}') {
        return None;
    }
    Some((key, j + 1))
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    /// `LanguageManager.cs:287` deserializes into
    /// `Dictionary<string, Dictionary<string, string>>`; Newtonsoft's
    /// `EnsureType` calls `Convert.ChangeType(value, typeof(string),
    /// CultureInfo.InvariantCulture)` for Number/Boolean tokens, so the port
    /// must coerce them instead of aborting the culture's remaining files.
    #[test]
    fn json_loader_coerces_number_and_bool_scalars_like_newtonsoft() {
        let mut m = LanguageManager::new();
        m.load_language_from_file_text_json(
            r#"{"A":{"Int":42,"Float":1.5,"Whole":1.0,"Yes":true,"No":false,"Text":"ok"}}"#,
            true,
        )
        .expect("scalar values load");
        assert_eq!(m.get_text_value("A.Int"), "42");
        assert_eq!(m.get_text_value("A.Float"), "1.5");
        assert_eq!(m.get_text_value("A.Whole"), "1");
        assert_eq!(m.get_text_value("A.Yes"), "True");
        assert_eq!(m.get_text_value("A.No"), "False");
        assert_eq!(m.get_text_value("A.Text"), "ok");
    }

    /// A JSON null becomes a null `string` in Newtonsoft and
    /// `LocalizedText.SetValue` throws `ArgumentNullException`
    /// (`LocalizedText.cs:55-58`); objects/arrays throw a
    /// `JsonSerializationException` — all three still fail the load.
    #[test]
    fn json_loader_rejects_null_and_non_scalars() {
        for bad in [
            r#"{"A":{"K":null}}"#,
            r#"{"A":{"K":[1]}}"#,
            r#"{"A":{"K":{}}}"#,
        ] {
            let mut m = LanguageManager::new();
            assert!(
                m.load_language_from_file_text_json(bad, true).is_err(),
                "must reject {bad}"
            );
        }
    }

    /// `LanguageManager.cs:287` deserializes the whole file into
    /// `Dictionary<string, Dictionary<string, string>>` before the loop, so a
    /// non-object category or leaf object/array rejects the file without any
    /// earlier entry being applied.
    #[test]
    fn a05_0183_rejects_bad_json_types_before_applying_any_entry() {
        for bad in [
            r#"{"A":{"Good":"one"},"B":{"Bad":{"Nested":1}}}"#,
            r#"{"A":{"Good":"one"},"B":{"Bad":[1]}}"#,
            r#"{"A":{"Good":"one"},"B":42}"#,
        ] {
            let mut m = LanguageManager::new();
            assert!(
                m.load_language_from_file_text_json(bad, true).is_err(),
                "must reject {bad}"
            );
            assert!(!m.exists("A.Good"), "no partial apply for {bad}");
        }
    }

    /// A `$` variation key reaches `AddVariant` before `LocalizedText.SetValue`
    /// (`LanguageManager.cs:308-313`), so a null variation value loads instead of
    /// failing the file.
    #[test]
    fn json_loader_accepts_null_variation_values() {
        let mut m = LanguageManager::new();
        m.load_language_from_file_text_json(r#"{"Town":{"Chatter$Day":null}}"#, true)
            .expect("null variation value loads");
        assert_eq!(m.try_get_variation("Town.Chatter", "Day"), Some(""));
        assert!(!m.exists("Town.Chatter$Day"));
    }

    /// Newtonsoft's `JsonTextReader` (`LanguageManager.cs:287`) accepts `//`/`/* */`
    /// comments, single-quoted strings and unquoted property names.
    #[test]
    fn json_loader_accepts_newtonsoft_comments_quotes_and_unquoted_names() {
        let mut m = LanguageManager::new();
        m.load_language_from_file_text_json(
            "{\n  // line comment\n  A: {\n    /* block */ 'K': 'it\\'s \"ok\"',\n    \"Url\": \"http://x//y\",\n  },\n}",
            true,
        )
        .expect("newtonsoft extensions parse");
        assert_eq!(m.get_text_value("A.K"), "it's \"ok\"");
        assert_eq!(m.get_text_value("A.Url"), "http://x//y");
    }

    /// `LanguageManager.cs:161` `{\$(\w+\.\w+)}` uses .NET Unicode `\w`
    /// (`L*`, `Mn`, `Nd`, `Pc`): a non-ASCII key expands, `Pc` (U+203F)
    /// expands, while a superscript two (`No`) is not part of a key.
    #[test]
    fn copy_commands_use_the_dotnet_unicode_word_class() {
        let mut texts = HashMap::new();
        for (key, text) in [("Ünïcödé.Kéy", "expanded"), ("A\u{203F}B.C", "pc")] {
            texts.insert(key.to_string(), LocalizedText::new(key, text, false));
        }
        assert_eq!(expand_copy_commands("{$Ünïcödé.Kéy}", &texts), "expanded");
        assert_eq!(expand_copy_commands("{$A\u{203F}B.C}", &texts), "pc");
        assert_eq!(expand_copy_commands("{$A\u{00B2}.B}", &texts), "{$A\u{00B2}.B}");
    }
}
