# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

(A desktop app for macOS, Windows and Linux, drawn natively with GPUI (Zed's Rust UI framework). Its look came from the HTML pages it started as, so the design language is web, not native.)

## Users

Path of Exile 1 players levelling a character from a Path of Building build: league starters, people levelling alts, and newer players copying a guide's PoB. They are mid-game, often in a fight or a map, and want to know the next passive points without alt-tabbing to PoB or a second screen.

## Product Purpose

It shows which passive points to take next. The player pastes a PoB build, picks a Tree spec and names their Character once. From then on the Corner panel shows the spec's Mini-tree with the next points numbered, and the points tick off by themselves as the game writes allocations to `Client.txt`. It succeeds when the player follows the build all the way through without ever looking it up or touching the app mid-session.

## Positioning

Three things together, which a second-screen PoB or a generic overlay can't honestly claim:

1. **It tracks itself.** Allocations are read from the game's own Client log, so taken points tick off with no input from the player.
2. **It lives inside the game.** The Corner panel shows only inside the Path of Exile window, toggled by the Panel hotkey.
3. **It stays clearly within the game's rules.** It reads the log, the clipboard and its own window only. It never reads game memory, injects code, edits game files or sends input to the game. Its only network requests are the player's own pathofexile.com profile (passives and gear), pathofexile.com's public league list (to name the current league), the pobb.in or pastebin link the player pasted as their Build, gem and item pictures and the passive tree's sprite sheets (which also hold the build banner's Ascendancy portrait) from GGG's image server (web.poecdn.com) in the Main window, an update check against its GitHub releases (at launch and every half hour), and the league's unique and gem prices from poe.ninja, only when the player presses Check prices. Trade links in the Items section open pathofexile.com/trade in the player's browser, and Cyclon's notes in the Guide section open definitivguide.com there; the app itself never calls either site.

## Operating Context

- **Main window** (opened when the app opens, and from the tray / menu bar: Open POE Tracker, or Settings… straight to that section): one ordinary window: the build banner on top (the Ascendancy's portrait, the followed Loadout, its Character, level and Ascendancy, Re-sync, and the passive and Ascendancy points), then the sections as tabs (Tree, Gems, Items and Guide; Build and Settings at the right), with room for more as features arrive. Tree, Gems and Items are headed by the Tree spec chips: one per spec, a click makes it the current one.
  - **Tree**: the whole Tree spec large, with zoom buttons and hover details; beside it, framed cards: the Next points (numbered, each with its first stat), the Refunds, the spec's Ascendancy as its own small tree headed by its name and Ascendancy points with its points listed apart, and every point in order.
  - **Gems**: the Skill set paired with the Tree spec beside the Character's socketed gems (imported from the public profile), each socket group a card with its sockets drawn as the game lays them out on an item (coloured by the gem's attribute, gold links, the gem's picture in each) beside the list of its gems, each marked had, missing, unlinked or optional, plus the gems to remove. A picker overrides the paired Skill set.
  - **Items**: the Item set paired with the Tree spec: a paperdoll of its gear, flasks and Tree jewels as the game's inventory lays them out (hover for the item, click for its row), beside checklist rows (Gear, Flasks, Tree jewels), each with the item's picture: a unique by name and base, anything else by base and PoB's mods, each with a Trade link that opens a pathofexile.com trade search in the browser. Check prices shows each unique's poe.ninja price and their total; rares aren't priced. A picker overrides the paired Item set.
  - **Guide**: the Leveling guide, Acts 1–10, every Guide step by act with the current one outlined; a click makes any step current. Quest hand-ins list the Build's gems to ★ take or $ buy (each once, ✓ when socketed, click to copy). Each hand-in names who to hand it to, and hand-ins that give passive points (22 Books of Skill, 2 for killing all bandits) or respec points say so. Level targets are marked behind / on target / ahead of the Character's level, Optional lines are tagged and dimmed, and each zone step links to Cyclon's notes. The route follows Cyclon's Definitiv Guide (in our own words), with steps spent in town headed Town visit N. The bandit choice lives here, kept per Character. Lines where the Build buys two or more gems carry a shop search to copy, one short unique piece of each gem's name joined with `|`, within the game's 50 characters. The bar on top shows the Run timer (with Restart timer), the passive point check and, from Act 5, the Kitava resistances; each act heading shows how long that act took against the best time.
  - **Build**: the list of named Loadouts, the followed one marked; a click follows another, and each row has Edit, Duplicate, Copy code (the Loadout as a Loadout code) and Delete, and Import code adds a Loadout from one. New loadout, Duplicate and Edit open the editor (nothing is created until Save, which returns to the list). The followed Loadout is named in the build banner on every section, and the app switches by itself when the log shows another Character with a Loadout levelling up. In the editor: name the Loadout, paste a PoB code or a pobb.in or pastebin link, pick the Tree spec and Character, and set the Seed (kept from the points the app already tracks for that Character, imported from a public profile, or "the first N points"). Saved with an explicit Save; an unsaved draft is kept and marked on the Build tab.
  - **Settings**: Language (English, Brazilian Portuguese or Spanish; follows the computer's language until the player picks one), Next points (1–15), the Game log path and Key binds, each saved as soon as it changes. A new Language shows in every window and panel at once.
  - Problems that stop the app working show as a banner across every section, each with a button to the fix.
  - A newer version found while the app runs shows in the tab strip (and the tray) with **Update now**; after an update, a What's new pop-up lists the changes once.
- **Corner panel**: a small, translucent in-game panel, top-right by default. The player zooms and moves its Mini-tree with the mouse. The spec's Ascendancy sits in a fixed inset at the Mini-tree's bottom-left. It takes the mouse but never the keyboard.
- **Gem panel**: a second small, translucent in-game panel (⌥/Alt+G), by default beside the gem level-up icons on the right edge, listing only the missing, unlinked and extra gems. Mouse only, draggable, never shown outside the game.
- **Guide panel**: a third small, translucent in-game panel (⌥/Alt+L), by default centred above the skill bar, showing the current Guide step with its ★ take / $ buy gems and the Character levels that get full experience in the current area (within 3 + level/16 of the area's level), marked under, in or over by the Character's level. Below the step: the **Run timer** (play time from the Client log's area changes, gaps over 15 minutes not counted), the **passive point check** (points on the tree against level − 1 plus the quests handed in so far, ▼ when fewer: points to spend or a skipped quest) and, from Act 5, the **Kitava resistances** (the worn gear's resistances from the last import minus Kitava's 30% or 60%, shown ahead of each Kitava fight; the passive tree isn't counted), with the **Splits** against the Personal best, the **Deaths** and the **Trials** done for the coming Labyrinth. **Warnings** head it when passive points wait to be spent or Kitava would leave a resistance negative, and once Act 10 is done it lists **After the campaign**. It moves on by itself when the Client log shows the Character entering the step's last area (or a later step's), and ‹ › move it by hand. Mouse only, draggable, never shown outside the game.
- Refunds show as *Refund pending* until the next area change or a Re-sync settles them.
- Terms are defined in `GLOSSARY.md` and must be used as written there: Build, Tree spec, Skill set, Item set, Items section, Ascendancy, Ascendancy points, Character, Seed, Next points, Refund, Pending refund, Mini-tree, Corner panel, Main window, Panel hotkey, Client log, Leveling guide, Guide step, Guide panel, Guide panel hotkey, Loadout, Town visit, Level target, Optional, Run timer, Shop search, Language, Spec switch, Gem swap, Deaths, Trial, Personal best, Loadout code, Warnings, After the campaign.

## Capabilities and Constraints

- Stack: Rust throughout. What the app knows and does is in `core/`; the GPUI shell (windows, panels, tray, hot keys, updater) is in `app/`. Tauri's bundler still packages it, so releases and updates are as they were (ADR 0004).
- The Corner panel must never take keyboard focus. While the game is in front, the app takes only its own key binds; every other key, Esc included, reaches the game.
- The panel is never shown outside the game window.
- Status: unsigned v0.x builds, published as public GitHub releases. macOS is the platform being tested; Windows and Linux build in CI but are untested.
- Auto-update is on from v0.5.4: it installs a signed update at launch, only offers one found later (it checks every half hour), and never restarts the app by itself while a panel is showing (ADR 0011).
- Undecided: distribution and any business model beyond free test builds.

## Brand Commitments

- Colours follow Path of Exile's own palette (user's direction, 2026-11-23), so the app reads as part of the game's world. This covers colour only: never use GGG's art, textures, logos or other assets, with these exceptions the owner approved, all in the Main window and all loaded from GGG's image server rather than bundled: the Gems section shows each gem's own picture (2026-11-24); the Tree section draws the passive tree with GGG's tree sprite sheets (2026-12-02), falling back to the plain Mini-tree when they can't load; and the Items section shows each item's picture, and the build banner shows the Ascendancy's portrait from the tree's sprite sheets (2026-12-09), each falling back to a drawn glyph or the class's start art when it can't load. The in-game panels stay free of GGG art.

## Evidence on Hand

- `README.md`, `GLOSSARY.md`, `docs/adr/`, and `docs/research/overlay-field-guide.md` (GGG policy, overlay windows on each OS, the log format).
- No users, testimonials, download counts or endorsements are on hand. Never invent them, and never imply GGG approves the app.

## Product Principles

1. **The game comes first.** Every in-game surface stays small, takes only the mouse, and gives way to the game.
2. **Zero upkeep after setup.** Anything the app can learn from the log or the profile, it learns itself instead of asking.
3. **Visibly rule-abiding.** Never do or suggest anything that would look like automation or memory reading.
4. **Speak the player's language.** Use the glossary terms and PoE/PoB vocabulary, not app jargon.

## Accessibility & Inclusion

- Color-blind safety: allocated points, Next points, a spec's later points, Refunds and Pending refunds must be distinguishable without relying on hue alone (use shape, numbering, outline, pattern or labels as well as color).
- Beyond the colour commitment under Brand Commitments, the visual direction is deliberately left open; it is not pinned to the current look.
