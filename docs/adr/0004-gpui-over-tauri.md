# GPUI instead of Tauri

Supersedes [0001](0001-tauri-over-electron.md).

The owner chose to rewrite the app's shell in GPUI (Zed's Rust UI framework) instead of Tauri. Tauri drew each window with a full web renderer (about 70 MB each), so the in-game panels were made on first show and destroyed 30 seconds after hiding, and macOS needed workarounds for WebKit's teardown. GPUI draws natively on the GPU from Rust, so there is one language from the parser to the pixels and no page/command bridge. Every feature and every test carries over. The look stays close to today's: Path of Exile's palette, Cinzel and Source Sans 3, the cards, the tree art. Small rendering differences are accepted.

The rewrite was done in three stages, finished in v0.22.0:

1. **Core.** Everything apart from the windows moves into the `core` crate (`poe-tracker-core`): builds, tree, Client log, Leveling guide, gems, items, prices, saved state, and the app's actions and views in `core::app`. A shell implements `app::Host` (hand over the state, hear an `Event`, open the Main window).
2. **Main window.** A GPUI app draws the Main window section by section from `core::app`'s views.
3. **In-game panels, tray, updater, CI.** The Corner, Gem and Guide panels as non-activating, always-on-top GPUI windows that never take keyboard focus. Then the tray, the global hot keys, the clipboard and file picker, the saved window frame, and the release workflow.

## Consequences

- **What the app knows and does goes in `core`; `app` only draws it and passes on what the player does.** `core` never depends on GPUI, so it can be tested, benchmarked and fuzzed without a window.
- GPUI has no updater. Ours (`app/src/updater.rs`) reads the same signed `latest.json` feeds (releases and `test-builds`), checks the same minisign signatures against the same public key, and installs the same bundle formats. The last Tauri release then updates straight into the GPUI app, and nobody reinstalls by hand.
- Tauri's bundler still packages the app: `scripts/release.mjs` builds the GPUI binary with cargo and runs `tauri bundle` with `app/tauri.conf.json`, so tauri-action makes the same installers, signatures and `latest.json` as before. Only the Tauri CLI stays; no Tauri crate is linked.
- GPUI has no tray or global shortcuts of the kind Tauri's plugins gave: they come from the `tray-icon` and `global-hotkey` crates (by Tauri's authors, used by those plugins). Moving, showing and hiding the in-game panels without taking focus is our own platform code on each window's native handle (`app/src/native.rs`); GPUI's pop-up windows are already non-activating and above other windows. GPUI itself gives the clipboard and the file picker.
- macOS is the tested platform, and the panels' in-game behaviour (no focus, above the game, hidden outside it) is checked there by the owner. Linux and Windows build in CI.
- `ui/` (HTML/JS) and `src-tauri/` are gone. The locales moved to `core/locales/`, which `core/build.rs` embeds; the tree art layout and the gem and item picture tables moved to `app/assets/` as JSON. The fonts are static instances of the same Cinzel and Source Sans 3 (`scripts/make_fonts.py`), since GPUI's text systems want one face per weight.
- What the web view kept in its storage (the last section, "Current league only", the Corner panel's zoom, the folded Ascendancy inset) is in `ui.json` in the config folder, and the Main window's frame in `main-window.json`: the first GPUI launch opens the Main window at its default size.
