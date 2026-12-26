// The app's own text in the player's Language. Each language is one core/locales/<tag>.json,
// embedded at build time (build.rs): flat dotted keys, plus `_meta.name` (the language's name in
// itself). English is the source of truth and fills in any key a language lacks. The pages get
// their strings from the `i18n` command; Rust's own messages go through `tr`.
use crate::locks::ReadWrite;
use serde::Serialize;
use serde_json::{Map, Value};
use std::sync::{OnceLock, RwLock};

include!(concat!(env!("OUT_DIR"), "/locales.rs"));

pub const ENGLISH: &str = "en";

struct Locale {
    tag: String,
    name: String,
    strings: Map<String, Value>,
}

fn locales() -> &'static [Locale] {
    static ALL: OnceLock<Vec<Locale>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut all: Vec<Locale> = LOCALES
            .iter()
            .map(|(tag, json)| {
                let mut strings: Map<String, Value> = serde_json::from_str(json).unwrap_or_else(|e| panic!("core/locales/{tag}.json: {e}"));
                let name = strings.get("_meta.name").and_then(Value::as_str).unwrap_or(tag).to_string();
                strings.retain(|k, _| !k.starts_with("_meta."));
                Locale { tag: tag.to_string(), name, strings }
            })
            .collect();
        // English first: the fallback, and the first language listed after "Follow system"
        all.sort_by_key(|l| (l.tag != ENGLISH, l.tag.clone()));
        all
    })
}

fn locale(tag: &str) -> &'static Locale {
    locales().iter().find(|l| l.tag == tag).unwrap_or(&locales()[0])
}

/// The language the app shows now (a tag from core/locales).
static CURRENT: RwLock<String> = RwLock::new(String::new());

pub fn current() -> String {
    let lang = CURRENT.read_ok().clone();
    if lang.is_empty() { ENGLISH.into() } else { lang }
}

/// Uses the player's choice, or the computer's language when they follow the system.
pub fn apply(setting: Option<&str>) -> String {
    let lang = resolve(setting, &system());
    *CURRENT.write_ok() = lang.clone();
    lang
}

/// The computer's language as the OS names it (e.g. "pt-BR", "es_MX"), "en" when unknown.
pub fn system() -> String {
    sys_locale::get_locale().unwrap_or_else(|| ENGLISH.into())
}

fn resolve(setting: Option<&str>, system: &str) -> String {
    let tags: Vec<&str> = locales().iter().map(|l| l.tag.as_str()).collect();
    setting.and_then(|s| tags.iter().find(|t| **t == s)).map_or_else(|| pick(system, &tags), |t| t.to_string())
}

/// The language that best matches `wanted`: the same tag, then the same base language
/// ("pt-PT" gets "pt-BR", "es-MX" gets "es"), then English.
fn pick(wanted: &str, tags: &[&str]) -> String {
    let wanted = wanted.split('.').next().unwrap_or("").replace('_', "-").to_lowercase();
    let base = |t: &str| t.split('-').next().unwrap_or("").to_lowercase();
    tags.iter()
        .find(|t| t.to_lowercase() == wanted)
        .or_else(|| tags.iter().find(|t| base(t) == base(&wanted)))
        .map_or_else(|| ENGLISH.into(), |t| t.to_string())
}

/// One language in the Settings picker.
#[derive(Serialize, Clone)]
pub struct Language {
    pub tag: String,
    pub name: String,
}

/// What a page needs: the language, its strings (English filling the gaps), and the picker.
#[derive(Serialize, Clone)]
pub struct Strings {
    pub lang: String,
    /// the player's choice; None follows the system
    pub setting: Option<String>,
    /// the language the system would give
    pub system: String,
    pub languages: Vec<Language>,
    pub strings: Map<String, Value>,
}

pub fn strings(setting: Option<String>) -> Strings {
    let lang = current();
    let mut strings = locale(ENGLISH).strings.clone();
    if lang != ENGLISH {
        strings.extend(locale(&lang).strings.clone());
    }
    Strings {
        lang,
        setting,
        system: resolve(None, &system()),
        languages: locales().iter().map(|l| Language { tag: l.tag.clone(), name: l.name.clone() }).collect(),
        strings,
    }
}

/// `key`'s text in the current language with each `{name}` filled in. A plural is an object of
/// plural forms picked by the `count` argument.
pub fn tr(key: &str, args: &[(&str, &dyn std::fmt::Display)]) -> String {
    let lang = current();
    let value = locale(&lang).strings.get(key).or_else(|| locale(ENGLISH).strings.get(key));
    let text = match value {
        Some(Value::String(s)) => s.as_str(),
        Some(Value::Object(forms)) => {
            let count = args.iter().find(|(k, _)| *k == "count").and_then(|(_, v)| v.to_string().parse::<u64>().ok()).unwrap_or(0);
            forms.get(plural(&lang, count)).or_else(|| forms.get("other")).and_then(Value::as_str).unwrap_or(key)
        }
        _ => key,
    };
    let mut out = text.to_string();
    for (name, value) in args {
        out = out.replace(&format!("{{{name}}}"), &value.to_string());
    }
    out
}

/// Whether `text` is `key`'s plain text in any language: a message kept from before the player
/// changed Language still matches.
pub fn is_any(key: &str, text: &str) -> bool {
    locales().iter().any(|l| l.strings.get(key).and_then(Value::as_str) == Some(text))
}

/// The CLDR plural category for a whole number (the UI uses Intl.PluralRules instead).
fn plural(lang: &str, n: u64) -> &'static str {
    let one = match lang.split('-').next().unwrap_or("") {
        "pt" | "fr" => n <= 1,
        _ => n == 1,
    };
    if one { "one" } else { "other" }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_any_matches_every_language() {
        for l in locales() {
            let text = l.strings.get("msg.private").and_then(Value::as_str).unwrap_or_default();
            assert!(is_any("msg.private", text), "{}", l.tag);
        }
        assert!(!is_any("msg.private", "something else"));
    }

    #[test]
    fn picks_the_closest_language() {
        let tags = ["en", "es", "pt-BR"];
        assert_eq!(pick("pt-BR", &tags), "pt-BR");
        assert_eq!(pick("pt_PT.UTF-8", &tags), "pt-BR");
        assert_eq!(pick("es-MX", &tags), "es");
        assert_eq!(pick("ES", &tags), "es");
        assert_eq!(pick("de-DE", &tags), "en");
        assert_eq!(pick("", &tags), "en");
    }

    #[test]
    fn the_players_choice_wins_over_the_system() {
        assert_eq!(resolve(Some("es"), "pt-BR"), "es");
        assert_eq!(resolve(None, "pt-BR"), "pt-BR");
        // a language that was removed falls back to the system's
        assert_eq!(resolve(Some("xx"), "es-AR"), "es");
    }

    #[test]
    fn every_language_is_embedded_with_its_name() {
        let names: Vec<_> = locales().iter().map(|l| (l.tag.as_str(), l.name.as_str())).collect();
        assert_eq!(names[0], ("en", "English"));
        assert!(names.contains(&("pt-BR", "Português (Brasil)")));
        assert!(names.contains(&("es", "Español")));
    }

    #[test]
    fn fills_in_names_and_plurals() {
        assert_eq!(plural("pt-BR", 0), "one");
        assert_eq!(plural("es", 0), "other");
        assert_eq!(plural("en", 1), "one");
        let s = tr("tray.open", &[]);
        assert_eq!(s, "Open POE Tracker");
    }
}
