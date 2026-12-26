# Translating POE Tracker

The app's own text (the Main window, the in-game panels, the tray menu, and the messages the app
writes) can be shown in any language that has a file in [`core/locales/`](../../core/locales). English
(`en.json`) is the source of truth; any key a language lacks shows in English. The player picks a
language under **Settings → Language**, or follows the computer's language.

Not translated (yet): the Leveling guide's step text, game names (gems, passives, zones, items),
mod lines and What's new. They stay in English.

## Add a language

1. Copy `core/locales/en.json` to `core/locales/<tag>.json`, where `<tag>` is a BCP 47 tag
   (`fr`, `de`, `pt-PT`, `es-ES`…). A computer set to a regional variant with no file of its own
   gets a file with the same base language (`es-MX` gets `es`).
2. Set `"_meta.name"` to the language's name in itself (`"Français"`); the Settings picker shows it.
3. Write `docs/translation/<tag>.md` with the term list (copy [`pt-BR.md`](pt-BR.md)): how each
   GLOSSARY term and each game word is said. Game words take **the game client's own word** in
   that language, even where GGG's website or trade site says something else.
4. Translate the values. Keep every `{placeholder}` and every HTML tag (`<b>`, `<small>`, `<br>`).
   A plural is an object of the forms `Intl.PluralRules` gives for that language
   (`{"one": "…", "other": "…"}` in English).
5. Run `python3 -I scripts/check_locales.py`. It fails on unknown keys, placeholder mismatches and
   missing plural forms, and lists keys not translated yet. CI runs it before every release.
6. Build the app (`cargo run -p poe-tracker`): `core/build.rs` embeds every file in `core/locales/`, so nothing
   else needs to change. Look at each in-game panel in the new language: they are small, and a
   longer word may need a shorter wording.

## Add a key

New text uses `t("area.key")` or `tf("area.key", &[("name", &value)])` in the GPUI app
(`app/src/text.rs`) and `i18n::tr("area.key", &[("name", &value)])` in `core`. A string may hold
`<b>`, `<small>` and `<br>`, which the app draws as bold, a dimmed aside and a line break. Add the English to `en.json`; the check
lists it as missing in the other languages until they catch up.

## Game client languages

Separately from the app's language, [`core/data/log-phrases.json`](../../core/data/log-phrases.json)
holds the game's own level-up line in each game client language, so a Character's level-ups are
read whatever language the game runs in. Adding one is a line there plus a test in
`core/src/clientlog.rs` with a real line from that client.
