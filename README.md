# POE Tracker

A small companion app for Path of Exile 1 that shows which passive points to take next. Paste a Path of Building build, pick a Tree spec, and press ⌥/Alt+P in game: a Corner panel inside the game window shows the whole spec as a Mini-tree with the next 5 points numbered. Points, mastery effects included, tick off by themselves as the game writes them to its `Client.txt` log. A Leveling guide walks you through the campaign, Acts 1–10, step by step, and moves on by itself as you enter each area, with a run timer, a passive point check and your resistances after Kitava along the way.

Status: unsigned test builds (v0.x) for macOS, Windows and Linux. macOS is the platform being tested; Windows and Linux build in CI but are untested. The words used here are defined in [`GLOSSARY.md`](GLOSSARY.md).

Website: [rodgons.github.io/poe-tracker-site](https://rodgons.github.io/poe-tracker-site/), with a live demo of the Corner panel and the downloads for each system.

## What it does

- **Main window**: one ordinary window: a build banner on top (Ascendancy portrait, Loadout, Character, level and points) and the sections as tabs. It opens when you open the app (or open it again while it runs: on macOS from Finder, Launchpad or Spotlight), and closing it leaves the app running in the menu bar / tray, with a Dock icon on macOS only while the window is open. The tray menu has **Open POE Tracker**, **Settings…** (straight to the Settings section) and **Quit POE Tracker**. The in-game panels are toggled only by their hotkeys.
  - **Tree**: the whole Tree spec large, every point in order (taken ✓, next numbered, then the rest), the Refunds in red with how many there are (Ascendancy ones included), hover details, and the choice of Tree spec.
  - **Gems**: the Build's Skill set for the current Tree spec, each gem with its picture, beside the gems socketed in your Character's gear (from your public pathofexile.com profile), each marked ✓ had, + missing, ⛓ unlinked (not linked to its group's main skill) or ○ optional, with the gems to − remove listed apart. **Check prices** shows each gem's poe.ninja price at the level and quality the Build wants, and what the missing ones cost in all. Pick another Skill set there if the one paired with your Tree spec isn't the one you want. Click a gem's name to copy it, say for a vendor's search.
  - **Items**: the Build's Item set for the current Tree spec: every gear piece, flask and tree jewel the Build expects, one row each. A unique shows its name and base; anything else its base and the mods PoB lists, ranges included. Each row has a **Trade ↗** button that opens a pathofexile.com trade search in your browser, in your Character's league, set to Instant Buyout: a unique by name, anything else by its exact base, with its life, resistance and attribute totals required plus all but one of its other mods. Anything but a unique also has **Any base ↗**: the same search for any base of its kind (any gloves, any sceptre). The app builds the link itself and never contacts the trade site. **Check prices** gets the league's prices from poe.ninja and shows each unique's price and what the Build's uniques cost in all; rares aren't priced, since their worth is in their mods. Pick another Item set there if the one paired with your Tree spec isn't the one you want.
  - **Guide**: the whole Leveling guide by act, every Guide step with its hints, done steps ticked and the current one outlined. At each quest hand-in it lists the Build's gems to collect: **★ Take** as the reward or **$ Buy** from the NPC, for the class of the Tree spec you follow, each gem once, dimmed with a ✓ when the Character already has it socketed. Click a gem name to copy it for the game's search. Click any step to make it the current one. Steps spent in town are headed **Town visit 1**, **2**… within each act, as in Cyclon's videos. **Level targets** say what level to be at and whether you're behind, on target or ahead; **Optional** things to do are tagged and dimmed; **Cyclon's notes ↗** opens Cyclon's page on the step's zone in your browser. Pick the Act 2 **bandit** choice here; each Character keeps its own place and choice. Where a line buys two or more gems, **Copy shop search** copies one search for the NPC's shop window that finds them all (one short piece of each name joined with `|`, within the game's 50 characters). The bar on top shows the **Run timer** with **Restart timer**, the **passive point check** and, from Act 5, the **Kitava resistances** (all three as in the Guide panel), and each act heading shows how long that act took beside your best time.
  - **Build**: paste a PoB code or a pobb.in / pastebin link, pick the Tree spec, and choose the Character. The points it already has are imported from its public pathofexile.com profile, or set by hand as "the first N points". Changes wait for **Save**.
  - **Settings**: Language (English, Português (Brasil) or Español; it follows your computer's language until you pick one), Next points, the game log, the **Run timer** (untick it to stop it for good: it no longer counts or shows, and your times so far are kept for when you tick it again) and key binds. Changes save straight away, and a new language shows in every window at once.
  - Problems that stop the app working (Input Monitoring off, ticking paused, `Client.txt` not found) show as a banner across every section, with a button to fix them.
- **Corner panel**: toggled with ⌥/Alt+P while Path of Exile is in front, and only ever shown inside the game window. Scroll to zoom the Mini-tree, drag to move it, and drag the title to move the panel. It takes the mouse but never the keyboard.
- **Gem panel**: toggled with ⌥/Alt+G while Path of Exile is in front, and only ever shown inside the game window, by default just left of the gem level-up icons on the right. It lists only what needs doing to match the Skill set: + missing and ⛓ unlinked gems by socket group, and − gems to remove, or "All gems match". Drag the title to move it; it remembers the spot. Its marks dim when your gems were last imported more than 10 minutes ago. Like the Corner panel it takes the mouse, never the keyboard.
- **Guide panel**: toggled with ⌥/Alt+L while Path of Exile is in front, and only ever shown inside the game window, by default centred just above the skill bar. It shows the current Guide step: what to do in this zone, ending with the area to enter next, with the Build's gems to take or buy at this step's quest hand-ins (click a name to copy it). Its bottom line shows whether the area you're in gives your level full experience: `● 7 | 10 | 13` when it does, or `▼ 3 too low` / `▲ 2 too high`. Entering that area moves it to the next step, and entering a later step's area skips ahead; towns, your hideout and earlier zones leave it where it is. ‹ › move it by hand. Above its bottom line:
  - **Run timer**: your campaign play time, counted from the area changes in `Client.txt`; a gap over 15 minutes is a break and isn't counted. It starts at the first area change it sees, and an act gets a time (and a best time across your Characters) only when the timer saw all of it.
  - **Passive point check**: the points on your tree against what your level and the quests handed in so far give (`30/32`), marked ▼ when you're short: points to spend, or a quest you skipped. It needs the Character's level, from a level-up in the log or the gear import.
  - **Kitava resistances**, from Act 5: your worn gear's fire, cold, lightning and chaos resistances from the last import, minus Kitava's penalty (30% after Act 5, 60% after Act 10), shown ahead of each fight too, with anything under 75% marked. The passive tree isn't counted. It needs the Character's gear imported from a public profile.
  - **Copy shop search** under lines that buy two or more gems, as in the Guide section. Drag its bottom line to move it. Mouse only, like the other panels.
  - **Splits**: how the run stands against your Personal best (your fastest whole run, Acts 1–10), or against your best act times added up before you have one: − ahead, + behind, live while an act runs slower. The Guide section's **Export splits** saves them as a LiveSplit `.lss` file.
  - **Deaths**: your Character's deaths from the log (`☠ 3`), with each act's count on its heading in the Guide section.
  - **Trials**: the Trials of Ascendancy done for the Labyrinth you're heading to (`Trials 4/6`). Entering a trial's area ticks it; tick or untick each one on its act's heading in the Guide section.
  - **Warnings** on top when passive points are waiting to be spent or Kitava would leave a resistance negative. Once Act 10 is done, the panel shows **After the campaign**: your last Tree spec, every passive point, capped resistances, the Merciless trials and Labyrinth, and your first maps, each ticked by the app when it can tell, or by you.
- **Tree specs by level**: when your level reaches a later Tree spec named for its levels ("Lvl 31-40"), the Corner panel and the Main window offer it: **Switch** or **Not now**. Settings can switch by itself instead. From three levels before, the Gem panel and the Gems section show the gems that change with it.
- **Loadout codes**: **Copy code** on a Loadout in the Build section copies it (Build, Tree spec, Character, points and Guide progress) as a code to keep or send to a friend; **Import code** adds one. A Character already here keeps its own points and progress.
- **Re-sync character** (the button in the Main window's build banner, on every section): imports the Character's points and gems again from pathofexile.com.
- **Gems stay current by themselves**: they're imported at Save and Re-sync, on area changes (at most once a minute) and when you open the Gems section, so a gem you just socketed shows within a minute or so.
- **Refunds in game**: the game logs a refund when you click the node, not when you Apply, so the panel marks it as a *Pending refund* and keeps the point. On your next area change the app checks your pathofexile.com profile once to see whether you applied it (or waits for Re-sync if the profile is private).

## Install a test build

Download from [Releases](https://github.com/rodgons/poe-tracker/releases). The builds are unsigned:

- **macOS**: open the `.dmg`, drag the app to Applications, then right-click it → Open the first time. If macOS says it's damaged, run `xattr -dr com.apple.quarantine "/Applications/POE Tracker.app"`. Allow it under System Settings → Privacy & Security → **Input Monitoring** so the hotkey works, then reopen it.
- **Windows**: run the `-setup.exe` and choose "More info → Run anyway" if SmartScreen warns.
- **Linux**: make the `.AppImage` executable and run it (X11 or XWayland).

## First run

1. Choose **Open POE Tracker** from the menu bar / tray icon and go to the **Build** section (the Main window also opens by itself when you open the app).
2. Paste a PoB export code or a pobb.in / pastebin link and press **Load build**.
3. Pick the **Tree spec** to follow and type your **Character** name. To import the points it already has, enter your pathofexile.com account (`Name#1234`, Characters tab public) and use **Find characters**; otherwise choose **Set by hand**. Press **Save**.
4. Optionally, in **Settings**, change **Next points** (how many the Corner panel numbers, 1–15, default 5) and check the **Game log** path; pick `Client.txt` yourself if it wasn't found.
   Under **Key binds**, click an action and press new keys to rebind it (the panel hotkey, the Gem panel hotkey, the Guide panel hotkey, hide, zoom and moving the view). Each needs Alt, Ctrl or Cmd held with it: while the game is in front the app takes its binds from the game, so a key alone would stop reaching the game, chat included. They take effect at once; **Reset to defaults** puts them back.
5. Switch to Path of Exile and press the panel hotkey, **⌥P** (macOS) or **Alt+P** (Windows/Linux) unless you changed it, to show or hide the Corner panel.

**Loadouts**: each saved Character + Build pairing is a named Loadout, and you can keep several, even for the same character (say, two PoBs you're comparing). The Build section lists them: click one to follow it, or use **Edit**, **Duplicate** and **Delete** on its row. **New loadout** and **Duplicate** open the editor (name, PoB, Tree spec, character, points taken), and nothing is created until you **Save**, which brings you back to the list. The loadout you're following is named in the build banner on every section. A character's taken points, league and Leveling guide step are shared by all its Loadouts, so a new Loadout for a character the app already follows can just keep them. When the game log shows a different character levelling up, the app switches to that character's last-used Loadout by itself.

When a Tree spec is complete the panel names the Build's next spec; switch to it in the Tree section (**Open tree…**).

## Ground rules

- Read the log, the clipboard and our own window only. Never read game memory, inject code or edit game files.
- Never send input to the game. While it's in front, the app takes its own key binds (the three panel hotkeys, and zoom/pan while the Corner panel is shown) so the game doesn't also act on them; every other key, Esc included, reaches the game untouched.
- Only the player's own pathofexile.com profile is fetched: its passives at setup, on Re-sync and once on the area change after a refund click; its gear (for the Gems section) at setup, on Re-sync, on area changes at most once a minute and when the Gems section opens. The Gems section also loads each gem's picture, and the Tree section the passive tree's sprite sheets, from GGG's image server (web.poecdn.com), and pathofexile.com's public league list is read to name the current league. **Check prices** in the Items and Gems sections, and only that, reads the league's unique and gem prices from poe.ninja, at most once every five minutes ([ADR 0003](docs/adr/0003-poe-ninja-prices.md)). A pobb.in or pastebin link is fetched when you load it as a Build. The only other request is the update check (below); [ADR 0006](docs/adr/0006-network-requests.md) has the whole list.
- **Updates**: from v0.5.4 the app checks this repo's latest release once at launch. If there's a newer one it installs it and restarts right away, or, if a panel is showing, adds **Restart to update** to the tray menu and the Main window's tab strip instead. From v0.11.2 it also checks every half hour while it runs; a newer version then shows as **Update now** in the tab strip and the tray, and is downloaded only when you click it. After updating, a **What's new** pop-up lists the changes once, taken from [`CHANGELOG.md`](CHANGELOG.md): add a `## x.y.z` section there for every version (a test fails without one). Updates are signed, and the app refuses any that doesn't match its built-in key.

## Develop

Rust throughout: what the app knows and does is in [`core/`](core) (builds, tree, Client log, Leveling guide, gems, items, prices, saved state), and the shell (Main window, in-game panels, tray, hot keys, updater) is a [GPUI](https://gpui.rs) app in [`app/`](app). Tauri's bundler still packages it ([`scripts/release.mjs`](scripts/release.mjs), [`app/tauri.conf.json`](app/tauri.conf.json)), so the installers, the updater's signatures and `latest.json` are as they were; see [ADR 0004](docs/adr/0004-gpui-over-tauri.md). On Linux, building needs the X11/Wayland, Vulkan and GTK development packages the CI workflows install.

```sh
pnpm install
cargo run -p poe-tracker                         # run the app
cargo test --workspace --lib --bins
pnpm fuzz                                        # random play against the app's rules
pnpm release build                               # build and bundle a release, as CI does
cargo bench -p poe-tracker-core --features bench   # how fast the app's busiest paths are
```

**Fuzzing** ([`tests/fuzz/app.spec.ts`](tests/fuzz/app.spec.ts)): [Bombadil](https://github.com/antithesishq/bombadil) plays the app's core at random (log lines, game restarts, clicks, Saves, in any order) and checks after every step that the rules in the glossary and the ADRs still hold ([ADR 0013](docs/adr/0013-fuzzing-the-core-with-bombadil.md)). It runs for five minutes on Linux or an Apple silicon Mac and names any rule that broke. CI plays two minutes before every build and publishes nothing if a rule breaks; the run's trace is kept with the workflow run as `fuzz-traces`. Options of `bombadil external fuzz` can be added, and a run played again from its trace in `target/fuzz/`:

```sh
pnpm fuzz --time-limit-fuzz 1h
node_modules/.bin/bombadil trace target/fuzz/<run>.bin   # what it did
pnpm fuzz --reproduce target/fuzz/<run>.bin
```

**Benchmarks** ([`core/benches/hot_paths.rs`](core/benches/hot_paths.rs)) time what the app does as you play: reading `Client.txt`, a play session through the log handler (parse, apply, save, redraw), each section's and panel's view, decoding a build, ordering a spec, the price table and loading the bundled tree and route. To see whether a change made any slower, save a baseline before and after it and compare them; [`scripts/bench_compare.py`](scripts/bench_compare.py) fails when one got over 15% slower (`--threshold` to change it):

```sh
cargo bench -p poe-tracker-core --features bench -- --save-baseline before   # on the old code
cargo bench -p poe-tracker-core --features bench -- --save-baseline after    # on the new code
python3 -I scripts/bench_compare.py before after
```

The `bench` workflow does this on every push to `main` or a `task/**` branch, against the commit the branch started from, after running the tests on Linux; the table is in the job summary.

Pushing a `task/**` branch builds all three platforms in CI and publishes a prerelease named after the version in `app/tauri.conf.json` (bump it with the workspace `Cargo.toml` and `package.json`), so bump the version for each new test build. Merging to `main` publishes that version as a full release, which is what installed apps update to: the updater reads `releases/latest/download/latest.json`, and GitHub's "latest" skips prereleases. Builds are signed for Tauri's updater (the `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` repo secrets), and CI uploads the `latest.json` update manifest with each release. A version that was already published as a prerelease must have that prerelease and its tag deleted before merging, or the release stays a prerelease. Every build also points the rolling `test-builds` prerelease's `latest.json` at itself (unless that already names a newer version), and an install with an empty `test-builds` file in its config folder updates from that feed instead, so it gets test prereleases as well as full releases: on macOS `touch ~/Library/Application\ Support/com.rodgons.poetracker/test-builds` (Windows `%APPDATA%\com.rodgons.poetracker\test-builds`, Linux `~/.config/com.rodgons.poetracker/test-builds`); delete the file to go back to full releases only. The `test-builds` release itself is not a build and must never be deleted. The bundled passive tree comes from [`scripts/extract_tree.py`](scripts/extract_tree.py) and the Tree section's art layout (`app/assets/tree-art.json`) from [`scripts/extract_tree_art.py`](scripts/extract_tree_art.py), both from the same skilltree-export tag, the gem picture table (`app/assets/gem-icons.json`) from [`scripts/extract_gem_icons.py`](scripts/extract_gem_icons.py), the item picture table (`app/assets/item-icons.json`) from [`scripts/extract_item_icons.py`](scripts/extract_item_icons.py) (the same RePoE export), and the Trade links' stat and base-category table (`core/data/trade-stats.json`) from [`scripts/extract_trade_stats.py`](scripts/extract_trade_stats.py), and the Leveling guide's route (`core/data/route.json`) from [`scripts/extract_route.py`](scripts/extract_route.py) from our own hand-written acts in `core/data/routes/` and the area, quest and gem data of an [exile-leveling](https://github.com/HeartofPhos/exile-leveling) checkout (re-check each against Cyclon's guide every league and update the date in its header); regenerate them each patch / league.

## Docs

- [`docs/adr/`](docs/adr): the decisions and the rules the app is built on.
- [`docs/translation/`](docs/translation): how the app is translated, how to add a language, and each language's term list.
- [`docs/research/overlay-field-guide.md`](docs/research/overlay-field-guide.md): the original research on GGG's policy, overlay windows on each OS and the log format.

## License

[GPL-3.0](LICENSE). You may use, change and share this app, but anything you distribute that is built from it must also be released under GPL-3.0 with its source.

The Leveling guide follows the route of [Cyclon's Definitiv Guide](https://www.definitivguide.com/docs/category/path-of-exile-1), written in our own words; the area, quest and gem data come from [exile-leveling](https://github.com/HeartofPhos/exile-leveling) by HeartofPhos (MIT), with quest data from poewiki (CC BY-NC-SA 3.0). See [`THIRD_PARTY_LICENSES.md`](THIRD_PARTY_LICENSES.md).

Path of Exile is a trademark of Grinding Gear Games. This is a fan-made tool, not affiliated with or endorsed by Grinding Gear Games.
