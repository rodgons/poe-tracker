# Glossary

**Build**: A Path of Building build the player wants to follow, imported from a PoB export code or a pastebin link.

**Tree spec**: One of the named passive trees stored inside a Build (e.g. "Level 30", "Final"). The player picks which Tree spec to follow.

**Skill set**: One of the named sets of gems stored inside a Build (e.g. "Level 1-30"), each made of socket groups of gems for one stage of the Build. The Skill set the player follows goes with the chosen Tree spec.
_Avoid_: Loadout, gem setup

**Item set**: One of the named sets of items stored inside a Build (e.g. "Early", "Endgame"), giving the item the Build expects in each gear and flask slot. Tree jewels belong to the Tree spec instead, not the Item set. The Item set the player follows goes with the chosen Tree spec, the same way the Skill set does.
_Avoid_: Gear set, loadout

**Items section**: The Main window section that shows the Item set: each slot's expected item (a unique by name, anything else by base and mods) with a Trade link to search for it. It shows what the Build expects, not what the Character wears.

**Check prices**: The button in the Items and Gems sections that fetches the league's prices from poe.ninja, for the Build's uniques and gems. Nothing is priced until the player presses it. Rares aren't priced.
_Avoid_: price check (Awakened PoE Trade's name for pricing a held item)

**Ascendancy**: The class's own small sub-tree (e.g. Necromancer, Juggernaut) that a Tree spec may include, with its own points earned in the Labyrinth rather than by levelling. Shown apart from the main passive tree, headed by its name.

**Ascendancy points**: The Ascendancy nodes of the chosen Tree spec, counted as taken out of the spec's total (e.g. "4 / 8"), apart from the main tree's count.

**Allocated node**: A passive tree node the player's character currently has.

**Loadout**: A named pairing of a Character and a Build (every Loadout has a name), with the Tree spec, Skill set and Item set chosen for it. The player can keep several, including several for the same Character, and follows one at a time. What belongs to the Character in the game (its Allocated nodes, league and place in the Leveling guide) is shared by all of that Character's Loadouts. When the Client log shows another Character levelling up, the app switches to that Character's most recently used Loadout, if it has one.
_Avoid_: Profile, build slot. (A Skill set or an Item set is never a Loadout.)

**Character**: The player's in-game character the app follows, named in the current Loadout. Every allocation in the Client log is credited to it, except while the log's latest level-up names a different character; then ticking pauses until the Character levels up again or the player re-syncs.

**Seed**: The starting set of Allocated nodes for the Character, taken once at setup or on re-sync. It is imported from the Character's public pathofexile.com profile, or set by hand as "the first N points" of the main tree plus how many Ascendancy points are taken, when the profile is private or the import fails. Live allocations in the Client log change it from then on.

**Next points**: The ordered handful of nodes in the chosen Tree spec that the player should allocate next. Not stored in the Build; derived from the Tree spec and the Allocated nodes. Main-tree only: the Ascendancy's remaining nodes are numbered on their own, apart from the Next points.

**Refund**: An Allocated node that the chosen Tree spec doesn't contain, so the player should take it back. Listed apart from the Next points. An Ascendancy node is a Refund only when the spec has an Ascendancy and the Character's matches it; if the Character's differs, the app shows one notice instead. Cluster jewel and Bloodline nodes are never Refunds; the app leaves them out entirely.

**Pending refund**: An Allocated node the player has clicked to refund in the game but may still Cancel. The game logs the click and nothing on Apply or Cancel, so the node stays Allocated until the next area change, when the app imports the Character from pathofexile.com to settle it (or until a Re-sync, if that import can't run).

**Mini-tree**: A small drawing of the whole Tree spec, showing Allocated nodes, the numbered Next points and the spec's later points, with nearby nodes outside the spec dimmed for context. The spec's Ascendancy, if it has one, is drawn as a separate inset beside it, headed by its name and Ascendancy points. A picture beside the game, not aligned with the game's own tree.

**Corner panel**: The small panel inside the game window (top-right unless the player drags it elsewhere) that holds the Mini-tree, the Tree spec's progress and any Refunds. Toggled by the Panel hotkey while Path of Exile is the frontmost app, and never shown outside the game. The player can zoom and move its Mini-tree with the mouse, but it never takes the keyboard from the game. Zoomed in, it centres on Next point 1, and each time a point is taken it moves to the new Next point 1, even if the player had moved it elsewhere.

**Main window**: The one ordinary app window, away from the game, under the Build banner and divided into sections the player moves between as tabs: **Tree** (the whole Tree spec large, every point in order, the Refunds and the choice of current Tree spec), **Gems** (the whole Skill set beside the Character's gems, each marked as had, missing or to remove), **Items** (the Item set the Build expects, each item with a Trade link), **Guide** (the whole Leveling guide, where the player can make any Guide step the current one), **Build** (choose the Loadout, paste the Build, pick the Tree spec, name the Character and set the Seed) and **Settings** (how many Next points, the Client log and the key binds). Opened on first launch and from the tray menu. It shows the Character's progress but never changes which nodes are Allocated.
_Avoid_: Setup window, Build window

**Build banner**: The top of the Main window, on every section: the followed Loadout's name, its Character with their level and Ascendancy (with the Ascendancy's portrait), and how many passive and Ascendancy points of the current Tree spec are taken. Clicking the Loadout's name opens the Build section's list.
_Avoid_: Header, sidebar

**Socket group**: One group of linked gems in a Skill set, as Path of Building keeps them: a main skill and its supports, shown in the Gems section as the sockets of one item. A group that only carries the guide author's heading is shown as a heading, not as sockets.
_Avoid_: Link group, setup

**Gem panel**: A second small panel inside the game window, apart from the Corner panel, that shows how the Character's socketed gems differ from the Skill set: the gems missing and the gems to remove. Toggled by the Gem panel hotkey, movable, and never shown outside the game.

**Gem panel hotkey**: The key combination, rebindable under Key binds, that toggles the Gem panel. Distinct from the Panel hotkey.

**Panel hotkey**: The key combination (⌥/Alt+P unless the player rebinds it under Key binds in the Main window's Settings section) that toggles the Corner panel. Distinct from the game's own key for opening the passive tree, which the app ignores. While the game is in front the app takes the Panel hotkey from it, because the game ignores modifiers and would otherwise read ⌥/Alt+P as P.

**Client log**: The `Client.txt` file the game appends to as things happen; the source of live allocation events.

**Leveling guide**: The route through the Path of Exile 1 campaign, Acts 1–10, split into Guide steps, telling the player what to do in each zone. It follows the Character on its own: entering the area that ends the current Guide step moves it to the next, and entering the area of a later step skips ahead to that step. It never moves back by itself; any other area (a town, the hideout, an earlier zone) leaves it where it is.
_Avoid_: Act tracker, campaign guide

**Guide step**: One step of the Leveling guide: what to do in the current zone, including which of the Build's gems to take as a quest reward or buy from a quest NPC, ending with the area to enter next. Entering that area completes the step.

**Town visit**: A Guide step spent in an act's town between zones (handing in quests, taking gems, buying), numbered in order within its act ("Town visit 3").
_Avoid_: Town trip, town stop

**Level target**: The level a Guide step advises the Character to have reached by that point (e.g. 12 before killing Merveil, fractions allowed), shown against the Character's current level as behind, on target or ahead. Advice only; it never holds back the Leveling guide.
_Avoid_: Recommended level, level check

**Run timer**: The Character's campaign play time, counted from the Client log's area changes. A gap over 15 minutes between two area changes is a break and isn't counted. Each act's time is kept, and the fastest time any Character took for each act is the best time. It can be turned off in Settings, for every Character: it then stops counting and shows nowhere until turned on again.
_Avoid_: Speedrun timer, splits

**Shop search**: A search for an NPC's shop window that finds every gem a Guide step's line buys, copied with a click.
_Avoid_: Regex, vendor string

**Language**: The language the app shows its own text in (the Main window, the in-game panels, the tray menu and its messages). It follows the computer's language unless the player picks one in Settings. Distinct from the language the game client runs in, which the player sets in the game; the app reads the Client log in either way.
_Avoid_: Locale, translation

**Optional**: A mark on a thing to do within a Guide step that the player may skip (e.g. a strongbox worth opening). A step is never Optional as a whole, since it ends by entering an area.
_Avoid_: Side content, extra

**Guide panel**: A third small panel inside the game window, apart from the Corner panel and the Gem panel, that shows the current Guide step. Toggled by the Guide panel hotkey, movable, mouse only, and never shown outside the game.

**Guide panel hotkey**: The key combination, rebindable under Key binds, that toggles the Guide panel. Distinct from the Panel hotkey and the Gem panel hotkey.

**Spec switch**: When the Character's level reaches a later Tree spec whose title names its levels ("Lvl 31-40", "Level 60"), the app offers it in the Corner panel and the Main window (Switch, or Not now, which isn't asked again for that Character), or switches by itself if Settings says so. Only from a Tree spec that names its levels too: one that doesn't was picked for another reason.

**Gem swap**: The gems that change with the next Spec switch (those its paired Skill set adds and drops), shown in the Gem panel and the Gems section from three levels before it. Not shown while the player has picked a Skill set by hand.

**Deaths**: The Character's deaths, counted per act from the Client log's death lines (in any game client language). Other players' deaths in the log don't count.

**Trial**: A Trial of Ascendancy on the route. Entering its area counts it as done (the log can't tell more); the player can tick or untick it on its act's heading in the Guide section. Six open the Labyrinth (Acts 1–3), three the Cruel Labyrinth (Acts 6–7) and three the Merciless Labyrinth (Acts 8–10).

**Personal best**: The fastest whole run, from the Twilight Strand to the end of Act 10, kept as each act's end time. The run in progress is measured against it (or, before there's one, against the best time of each act added up) as **Splits**: − ahead, + behind. Exported to LiveSplit as a `.lss` splits file.

**Loadout code**: A Loadout as text to copy and paste ("POET1-…"): its Build as pasted (a code or a link), Tree spec, Skill and Item set picks, Character, points and Leveling guide progress. Importing one adds a Loadout; its Character's points and progress come with it only when the app has none for that Character yet.

**Warnings**: The Guide panel's line on top when something will go wrong soon: passive points waiting to be spent (or a skipped quest), or a resistance Kitava would leave negative.

**After the campaign**: What's left once Act 10 is done: follow the Build's last Tree spec, spend every passive point, cap the elemental resistances, do the Merciless Trials and Labyrinth, and run the first maps. Each is ticked by the app when it can tell, or by the player.
