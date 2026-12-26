# GPUI instead of Tauri

Supersedes [0001](0001-tauri-over-electron.md).

The owner chose to rewrite the app's shell in GPUI (Zed's Rust UI framework) instead of Tauri. Tauri drew each window with a full web renderer (about 70 MB each), so the in-game panels were made on first show and destroyed 30 seconds after hiding, and macOS needed workarounds for WebKit's teardown. GPUI draws natively on the GPU from Rust, so there is one language from the parser to the pixels and no page/command bridge. Every feature and every test carries over. The look stays close to today's: Path of Exile's palette, Cinzel and Source Sans 3, the cards, the tree art. Small rendering differences are accepted.

The rewrite happens in stages on `rewrite/gpui`, each its own pull request:

1. **Core.** Everything apart from the windows moves into the `core` crate (`poe-tracker-core`): builds, tree, Client log, Leveling guide, gems, items, prices, saved state, and the app's actions and views in `core::app`. A shell implements `app::Host` (hand over the state, hear an `Event`, open the Main window). The Tauri app runs on top of `core` unchanged, so this stage ships no visible change.
2. **Main window.** A GPUI app draws the Main window section by section from `core::app`'s views.
3. **In-game panels, tray, updater, CI.** The Corner, Gem and Guide panels as non-activating, always-on-top GPUI windows that never take keyboard focus. Then the tray, the global hot keys, the clipboard and file picker, the saved window frame, and the release workflow.

## Consequences

- GPUI has no updater. Ours reads the same signed `latest.json` feeds (releases and `test-builds`), checks the same minisign signatures, and installs the same bundle formats. The last Tauri release then updates straight into the GPUI app, and nobody reinstalls by hand.
- GPUI has no tray, global shortcuts, clipboard writes from unfocused windows or file dialogs of the kind Tauri's plugins gave. Each comes from a small crate or our own platform code.
- macOS is the tested platform, and the panels' in-game behaviour (no focus, above the game, hidden outside it) is checked there by the owner at each stage. Linux and Windows build in CI.
- `ui/` (HTML/JS) is deleted once the GPUI shell covers everything it drew. Until then the locales stay in `ui/locales/`, which `core/build.rs` embeds.
