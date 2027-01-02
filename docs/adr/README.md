# Decisions

The rules the app is built on, and why. Each file is one decision; the ones in force are the rules to follow. To change a rule, change its ADR in the same pull request, or add one that supersedes it.

| ADR | The rule |
| --- | --- |
| [0001](0001-tauri-over-electron.md) | *Superseded by 0004.* Tauri, not Electron |
| [0002](0002-hand-written-route-over-exile-leveling.md) | The route follows Cyclon's guide, in our own words; areas, quests and gems are exile-leveling's |
| [0003](0003-poe-ninja-prices.md) | Prices come from poe.ninja, only when the player asks; rares have none |
| [0004](0004-gpui-over-tauri.md) | `core` knows and does everything, `app` only draws it with GPUI; Tauri's bundler packages it |
| [0005](0005-within-the-games-rules.md) | Read the log, the clipboard and our own window; never touch the game |
| [0006](0006-network-requests.md) | The full list of hosts the app contacts, and when |
| [0007](0007-panels-never-get-in-the-way.md) | Panels never take the keyboard and show only over the game |
| [0008](0008-the-log-drives-progress.md) | The Client log drives progress; the profile only corrects it |
| [0009](0009-one-saved-state.md) | One file, saved as things happen; progress belongs to the Character |
| [0010](0010-ggg-art-only-from-ggg.md) | GGG's art only in the Main window, loaded from GGG |
| [0011](0011-updates-and-releases.md) | Signed updates, never mid-game; what every release must have |
| [0012](0012-language-and-terms.md) | English is the source of truth; use the glossary's terms |
| [0013](0013-fuzzing-the-core-with-bombadil.md) | The core is fuzzed against written rules with Bombadil |
