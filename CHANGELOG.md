# Changelog

What changed in each version, as the app shows it once after updating. Newest first; each
version is a `## x.y.z` heading followed by `- ` bullets written for players.

## 0.24.3

- Saving a Loadout under a different Character no longer loses the points the first one had just taken.
- When another Character levels up after a game restart, what you set by hand stays: your bandit choice, ticked trials and checklist, your place in the Guide and a Run timer reset.
- Another Character's run is no longer kept as your Personal best.
- Closing the app right after starting the game no longer counts the break as play time on the Run timer.

## 0.24.2

- Uses less memory: the passive tree's pictures are let go of once drawn, and when you leave the Tree section. The download is smaller too.

## 0.24.1

- The game log is read as fast as before 0.24.0 again, and the Gems section redraws faster: 0.24.0's death lines and gem swaps had slowed both down.

## 0.24.0

- **Tree specs by level**: when your level reaches a later Tree spec named for its levels ("Lvl 31-40"), the Corner panel and the Main window offer it: **Switch** or **Not now**. Settings can switch by itself instead.
- **Gem swaps**: from three levels before that spec, the Gem panel and the Gems section show which gems it adds and drops.
- **Deaths**: your Character's deaths, from the game's log, next to the Run timer and on each act's heading in the Guide section.
- **Trials of Ascendancy**: entering a trial's area ticks it. The Guide panel counts the ones done for your next Labyrinth, and each act's heading in the Guide section lists its trials to tick or untick.
- **Splits**: the Run timer shows how you stand against your Personal best (your fastest whole run), or your best act times added up until you have one: − ahead, + behind. **Export splits** in the Guide section saves them as a LiveSplit file.
- **Loadout codes**: **Copy code** on a Loadout copies it (Build, Tree spec, Character, points and Guide progress) to keep or send to a friend, and **Import code** adds one. A Character you already have keeps its own points.
- **Warnings** on top of the Guide panel when passive points are waiting or Kitava would leave a resistance negative.
- **After the campaign**: once Act 10 is done, a checklist of what's left (last Tree spec, passive points, resistances, Merciless trials and Labyrinth, first maps), ticked by the app when it can tell.

## 0.23.1

- What's new shows its **bold** words in bold again, not between asterisks.
- Points, levels and Guide steps from the game log are saved without making the app wait on the disk, and they're all saved when it quits.
- If you haven't picked a log file, the app looks for the game's log every 15 seconds, not twice a second.
- A picture that didn't load (offline, or a server hiccup) is tried again after a minute instead of staying blank until a restart, and a damaged picture on disk is downloaded again.
- The Main window opens where you left it only while that spot is on a screen, so it no longer opens off-screen after you unplug a monitor.
- macOS: an update that can't replace the app now says so, instead of restarting into the old version and finding the same update again.

## 0.23.0

- A Loadout no longer needs a Character: tick **Don't link a character** in the Build section and set the points by hand. Points and Guide progress then count for whoever plays, unless that Character has a Loadout of its own.
- **Mark act done** beside each act in the Guide section moves the Guide on to the next act, for an act you've already played through.

## 0.22.2

- The app is rebuilt on a new engine: it draws its windows itself instead of through a built-in web browser, so it starts faster, uses far less memory, and the in-game panels show at once every time.
- Everything works as before: your Loadouts, points, Guide progress, key binds and settings carry over, and updates keep installing by themselves.
- The Main window remembers its size and position again after this update; the first time, it opens at its usual size.

## 0.21.1

- Playing another character no longer changes the one you follow. Until a character levels up, the app doesn't know who is playing: it now holds back passive points, refunds and Guide progress from that time, and gives them to the right character once one levels up. Your own level-up, **Save** or **Re-sync** keeps them.
- A key bind now needs **Alt**, **Ctrl** or **Cmd**. A single key took that key away from the game, even in chat. Binds saved without one go back to their defaults.
- One error inside the app no longer leaves every window stuck until you restart it.
- The Guide keeps its place when a saved step is past the end of a shorter route, instead of starting over.
- Changing Tree spec in the Tree section also clears the Item set you picked for the old spec.
- A failed price check no longer stays on screen after your Character's league changes.
- On Windows, the app finds `Client.txt` in a Steam library on another drive and in an Epic Games install.
- Saving is safer on a power cut, and a settings file the app can't read is kept next to older ones instead of over them.

## 0.21.0

- **Check prices** in the Items and Gems sections gets your league's prices from poe.ninja. Each unique shows its price, and the top shows what the Build's uniques cost in all. In Gems, each gem shows its price at the level and quality the Build wants, with the total for the gems you're missing.
- A price with only a few listings is dimmed and marked "?", since it's a guess. Rares aren't priced, because their worth is in their mods: use Trade ↗ for those.
- Prices are fetched only when you press the button, never in the background.

## 0.20.3

- **Items**: an item you wear in two slots (the same ring on both hands, the same flask in several flask slots) now shows in every one of them on the paperdoll, not just the first.
- **Items**: empty paperdoll slots, like the off-hand next to a two-handed weapon, fill their whole space like the game's inventory instead of showing as a small box.
- **Gems**: after you change Language, a private profile still gets its own message explaining what to change on pathofexile.com.
- The Corner panel's missing-permission warning appears and clears as soon as the permission changes, and dragging the Gem and Guide panels is smoother.

## 0.20.2

- **Items**: weapons and shields now show whole in the Items list instead of cut in half, and flasks keep their real shape instead of looking stretched.
- **Build banner**: the Ascendancy portrait now zooms in on your Ascendancy's character instead of showing the whole round plate.

## 0.20.1

- **A new look for the Main window**, closer to a build guide you can see at a glance. Everything it did before is still there.
- **Build banner** on top of every section: your Ascendancy's portrait, the loadout you follow, your Character's level, and how many passive and Ascendancy points you've taken. The sidebar is gone; the sections are tabs under the banner.
- **Tree spec chips** head the Tree, Gems and Items sections: click one to follow that spec.
- **Tree**: the next points are big numbered cards showing what each one gives, your Ascendancy has its own card with its little tree (no longer covering the passive tree), and there are zoom buttons.
- **Gems**: each socket group is drawn like the item it goes in: coloured sockets with the gems' pictures, gold links, a broken link where a gem isn't linked, and an empty dashed socket where one is missing.
- **Items**: item pictures everywhere, and a paperdoll of your gear, flasks and jewels laid out like the game's inventory. Hover one to see it, click it to jump to its row.
- Hover details look like the game's own tooltips.

## 0.19.8

- Opening the app now opens its window, not only the tray icon. Closing the window leaves the app running in the tray, and opening the app again brings the window back (on macOS also from Finder, Launchpad or Spotlight).
- macOS: the Dock icon now shows while the window is open.

## 0.19.5

- **Trade ↗** and **Any base ↗** searches now show Instant Buyout listings only, so everything they find can be bought straight away, without whispering anyone.
- macOS: fixed the app crashing while you play, about half a minute after a panel was hidden. The crash log 0.19.2 added found the cause, so it's gone again: the app no longer writes `~/Library/Logs/POE Tracker/exceptions.log` (you can delete it).

## 0.19.2

- **How many points to refund**: the Corner panel now says how many Refunds your tree has, as in `Refund (3): …`, and the Tree section's Refund list counts and lists the Ascendancy's too. Points you've clicked to refund but not yet applied still count until you apply them.
- macOS: to track down a crash some players see after taking a point, the app now writes any error from macOS's window system to `~/Library/Logs/POE Tracker/exceptions.log`. Nothing is sent anywhere.

## 0.19.0

- **Turn the Run timer off** in Settings: untick it and the timer stops counting and no longer shows in the Guide section or the Guide panel, for every Character, until you tick it again. Your times so far are kept.

## 0.18.1

- The passive tree can now be dragged anywhere, including the sides your build doesn't use, and scrolled out until the whole tree fits. The zoom-to-whole-spec key still brings you back to your build.

## 0.18.0

- Gems import again. pathofexile.com changed how it sends item details, and the Gems section said "Account not found" even though your account was fine.
- When pathofexile.com answers in a way the app doesn't understand, it now says so, not "Account not found".
- Until you choose a build, the app opens on the Build section, and Tree, Gems, Items and Guide stay locked (Settings stays open).
- The Tree section shows the passive tree as it looks in game: GGG's own node icons, frames and backgrounds, with your taken points lit in gold and the next ones numbered. The art loads from GGG's image server; without internet you get the plain drawing.
- The in-game panel's tree, when zoomed in, now follows the next point to take: take one and it moves to the next, even across the tree.
- Uses far less memory: the panels and the Main window are only kept while you use them. Running in the tray it now takes under 100 MB, down from over 500 MB.

## 0.17.3

- A test of the macOS signing: Input Monitoring should stay allowed through this update.

## 0.17.2

- macOS: updates no longer turn off Input Monitoring. The app is now signed the same way every time, so after allowing it once more for this update, it stays allowed through later ones.

## 0.17.1

- Gem pictures in the Gems section show as one gem again: for many gems, the gold adornment was drawn apart from the gem beside it.

## 0.17.0

- **Run timer** in the Leveling guide: your campaign play time from the game's log (breaks over 15 minutes don't count), how long each act took, and your best time per act. Restart it from the Guide section.
- **Passive point check**: the guide compares the points on your tree with what your level and the quests so far give, and marks it when you're short (points to spend, or a skipped quest).
- **Kitava resistances**: from Act 5, the guide shows your gear's resistances after Kitava's penalty (−30%, then −60% after Act 10), ahead of each fight, with anything under 75% marked.
- **Shop searches**: when a step buys two or more gems, copy one search for the NPC's shop window that finds them all.
- Fixed a crash on Linux when the window in front closed at the wrong moment, and garbled log lines in non-English game clients. The guide also does less work while the app is hidden.

## 0.16.3

- Act 2's Crypt now has directions: which wall leads to both the trial and the way down to Level 2, and where to find the Altar room and the Golden Hand.

## 0.16.2

- Taking a mastery in game now moves the tree tracker on to your next point; before, it waited for a Re-sync.
- Act 8 in the Leveling guide follows the main road: Grain Gate, Imperial Fields, Solaris Temple, then back through the Solaris Concourse and the Hidden Underbelly to the Bath House. It used to send you into the Underbelly first and got stuck when you took the road.
- Act 10 reminds you to talk to Bannon in Oriath Docks: that's what makes him Innocence, who opens the Canals.

## 0.16.1

- Quest hand-ins in the Leveling guide now say who to hand them to ("Hand in The Cloven One **to Bestel**") and what they give: **+ 1 passive point**, **+ 2 passive points** for killing all bandits, or **↺ respec points**.
- More directions in the guide: Act 6 after Fallen from Grace now previews the bosses ahead (Shavronne & Brutus, Abberath, Ryslatha) and explains the Ridge, the Lower Prison, Shavronne's Tower and the Prisoner's Gate, and 32 more steps across the acts now say where the exit is.
- The Corner panel spells out which effect to pick when a mastery is among your Next points.

## 0.16.0

- The Guide's full-experience line now says what it means: **Full XP at level 9–15** for the area you're in, or how many levels you're under or over that band.
- Zone layouts and Directions are gone from the Guide panel; they didn't work well enough. Something better may come later.

## 0.15.0

- The app now speaks **Português (Brasil)** and **Español** as well as English: the Main window, the in-game panels, the tray menu and the app's messages. It follows your computer's language; pick another under **Settings → Language**, and every window switches at once. The Leveling guide's steps and game names stay in English for now.
- Playing with the game itself in Portuguese, Spanish, French, German, Russian, Thai or Korean? The app now reads your Character's level-ups there too, so it knows who is playing, switches loadouts by itself and keeps the Guide's level current.

## 0.14.1

- Fixed: the Corner panel said “No build yet” after saving a loadout or taking a point, until the app was restarted.

## 0.14.0

- The whole Leveling guide, Acts 1 to 10, now follows Cyclon's Definitiv Guide, rewritten in our own words, with each act's trips to town as numbered **Town visits**.
- Level targets where Cyclon gives one (23.5 before the Docks, 31 in the Crystal Veins), and his optional detours tagged **Optional**: the second Quicksilver Flask, the Library, General Gravicius, the Silver Locket and more.
- The Labyrinth is a single line in Acts 4, 8 and 10, so running it earlier never holds the guide back.
- The **League start** switch is gone: there is one route for every character. The bandit choice stays.
- A character already partway through the campaign picks up its place again on the next new zone it enters.

## 0.13.0

- The Leveling guide's Act 1 now follows the route of Cyclon's Definitiv Guide, rewritten in our own words: the Mud Flats before the Tidal Island, a portal at the bridge for the Flooded Depths, and the Allflame before Fairgraves.
- Every trip to town in Act 1 is a step of its own, headed **Town visit 1**, **2**… as in Cyclon's video, so the gems to take and buy show at the right visit.
- Level targets: the guide says what level to be at (4 after Hailrake, 11.5 before Merveil) and marks whether you're behind, on target or ahead.
- Optional things to do, like the Chemist's Strongbox, are tagged and dimmed.
- Each step in the Guide section links to Cyclon's notes on that zone (**Cyclon's notes ↗**).
- Act 1 no longer changes with **League start**; the switch still applies to Acts 2–10.

## 0.12.0

- Easier to read everywhere: stronger contrast, clearer headings, and the current, next and refund points stand out from each other, in the Main window and the in-game panels.
- A sharper text font, bundled with the app, and drawn icons for gem marks and Guide steps, so they look the same on every system.
- The in-game panels are slightly more solid over the game.
- Fixed: re-syncing, or a refund being checked, while the app switched loadouts could put one character's points into another loadout.
- Fixed: the Gems section could stay on "Importing…".
- Fixed: Trade links could stay on Standard until restart when the league lookup failed.
- Fixed: a panel hotkey pressed right after switching to the game could be ignored.
- Smoother while playing: points ticking, zooming and dragging the Corner panel do less work, and the app saves less often.

## 0.11.3

- The tray menu is shorter: **Open POE Tracker**, **Settings…** and **Quit POE Tracker**. The sections, Loadouts and Re-sync are in the main window's sidebar.
- The in-game panels now open and close only with their hotkeys, not from the tray.

## 0.11.2

- The app now checks for updates while it's open, not only at launch. When a new version is out, a button in the sidebar (and an item in the tray menu) offers to update right away.
- After an update, this list of what's new shows once.

## 0.11.1

- The Build section lists your loadouts. Click one to follow it; Edit, Duplicate and Delete sit on each row.
- New loadout and Duplicate open an editor, and nothing is created until you Save.
- Every loadout has a name, and the one you're following is named in the sidebar on every section.
- A new loadout for a character the app already follows can keep the points it already tracks.

## 0.11.0

- Loadouts: keep several Character + Build pairings, even for the same character, and switch between them in the Build section or the tray.
- A character's taken points, league and Leveling guide step are shared by all its loadouts.
- When the game log shows another character with a loadout levelling up, the app switches to it by itself.

## 0.10.3

- Click the Ascendancy's header to fold it away when it covers the passive tree; click again to bring it back.

## 0.10.2

- Esc no longer hides any panel: each panel opens and closes only with its own hotkey or the tray.

## 0.10.1

- A clearer Zone layout pick in the Guide panel.

## 0.10.0

- Zone layouts and Directions in the Guide panel: pick the layout that matches your minimap and get arrows past the step's objectives to its exit.
