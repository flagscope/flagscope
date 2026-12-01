//! Every text the window shows, from the embedded translation files (AD-41).

use std::collections::HashMap;
use std::sync::OnceLock;

include!(concat!(env!("OUT_DIR"), "/languages.rs"));

/// The chosen language's texts, over English.
struct Texts {
    english: HashMap<&'static str, &'static str>,
    chosen: HashMap<&'static str, &'static str>,
}

static TEXTS: OnceLock<Texts> = OnceLock::new();

/// Parses one translation file: `key = text` lines, `#` comments, blank lines.
fn parse(file: &'static str) -> HashMap<&'static str, &'static str> {
    file.lines()
        .filter(|line| !line.trim().is_empty() && !line.starts_with('#'))
        .filter_map(|line| line.split_once(" = "))
        .collect()
}

/// The file of the language `tag`, if embedded.
fn language(tag: &str) -> Option<&'static str> {
    LANGUAGES
        .iter()
        .find(|(t, _)| *t == tag)
        .map(|&(_, file)| file)
}

fn texts() -> &'static Texts {
    TEXTS.get_or_init(|| {
        let english = parse(language("en").unwrap_or_default());
        let chosen = std::env::var("FLAGSCOPE_LANG")
            .ok()
            .and_then(|tag| language(&tag))
            .map(parse)
            .unwrap_or_default();
        Texts { english, chosen }
    })
}

/// The text of `key` with each `{name}` replaced by its value. A key missing in
/// the chosen language falls back to English; one missing in English shows as
/// the key itself, and the test `every_key_in_the_code_is_in_english` catches it.
pub fn t(key: &str, values: &[(&str, &str)]) -> String {
    let texts = texts();
    let text = texts
        .chosen
        .get(key)
        .or_else(|| texts.english.get(key))
        .copied()
        .unwrap_or(key);
    values.iter().fold(text.to_owned(), |text, (name, value)| {
        text.replace(&format!("{{{name}}}"), value)
    })
}

/// The plural form of `key` for `count`, with `{count}` and `values` filled in.
// shortcut: English plural rule (one for 1, other otherwise) for every language;
// a language with other plural forms needs CLDR rules here.
pub fn tn(key: &str, count: usize, values: &[(&str, &str)]) -> String {
    let form = if count == 1 { "one" } else { "other" };
    let count = grouped(count);
    let mut all = vec![("count", count.as_str())];
    all.extend_from_slice(values);
    t(&format!("{key}.{form}"), &all)
}

/// `n` with its digits in groups of three, as `7,402`.
// shortcut: the English group separator for every language; a language that
// groups digits otherwise needs its separator in its file.
pub fn grouped(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_test_language_wraps_every_english_text() {
        let english = parse(language("en").unwrap());
        let test = parse(language("qps").unwrap());
        let mut keys: Vec<_> = english.keys().collect();
        keys.sort();
        let mut test_keys: Vec<_> = test.keys().collect();
        test_keys.sort();
        assert_eq!(keys, test_keys);
        for (key, text) in &english {
            assert_eq!(test[key], format!("[[{text}]]"), "{key}");
        }
    }

    #[test]
    fn every_key_in_the_code_is_in_english() {
        let english = parse(language("en").unwrap());
        for source in [include_str!("app.rs"), include_str!("main.rs")] {
            for (call, plural) in [("t(\"", false), ("tn(\"", true)] {
                for (at, _) in source.match_indices(call) {
                    // Only calls of `t` and `tn` themselves, not `split("` and the like.
                    if source[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_') {
                        continue;
                    }
                    let key = source[at + call.len()..].split('"').next().unwrap();
                    if plural {
                        for form in ["one", "other"] {
                            assert!(
                                english.contains_key(format!("{key}.{form}").as_str()),
                                "{key}.{form}"
                            );
                        }
                    } else {
                        assert!(english.contains_key(key), "{key}");
                    }
                }
            }
        }
    }

    #[test]
    fn values_and_plurals_are_filled_in() {
        assert_eq!(tn("pending", 1, &[]), "1 change ready");
        assert_eq!(tn("pending", 3, &[]), "3 changes ready");
        assert_eq!(
            t("status.selection", &[("name", "Alpha"), ("id", "7")]),
            "Alpha · 7"
        );
        assert_eq!(
            tn("status.components.more", 461, &[("components", "a, b, c")]),
            "a, b, c and 461 more"
        );
        assert_eq!(tn("pending", 1_234, &[]), "1,234 changes ready");
    }

    #[test]
    fn numbers_are_grouped_by_thousands() {
        for (n, text) in [
            (0, "0"),
            (999, "999"),
            (7_402, "7,402"),
            (1_234_567, "1,234,567"),
        ] {
            assert_eq!(grouped(n), text);
        }
    }
}
