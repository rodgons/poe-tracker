# English is the source of truth; the glossary's words are the app's words

The app's text is one flat file per language in `core/locales/`, embedded at build time: adding a language is adding a file. English has every key, and fills in for any a language lacks. The app follows the computer's language until the player picks one, and the game client's language is separate from both ([0008](0008-the-log-drives-progress.md)).

Code, docs, tests and the app's text use the terms in `GLOSSARY.md` as defined there, and each language has its own list in `docs/translation/`, which takes the game client's own word for anything from the game.

## Consequences

- `scripts/check_locales.py` stops a release on an unknown key, different placeholders or a missing plural form. A missing translation only warns.
- Step text, game names, mods and What's new stay in English.
