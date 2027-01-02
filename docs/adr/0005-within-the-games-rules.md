# Only read the log, the clipboard and our own window

Overlays and helpers live or die by GGG's policy, which allows reading `Client.txt` and forbids reading memory and automating play (docs/research/overlay-field-guide.md). So the app reads the Client log, the clipboard and its own windows, and nothing else of the game's. It never reads the game's memory, injects code, edits game files or sends it a key or a click. Anything that would need one of those is left out, however useful: the app can't ask the game for an item, a tree or an inventory, and can't paste a shop search for the player.

## Consequences

- What the log doesn't say, the app can't know. A refund is logged on the click but not on Apply, so it's *pending* until an import settles it ([0008](0008-the-log-drives-progress.md)); a Trial counts on entering its area, since the log never says it was completed.
- What the game must receive, the player types: the app copies gem names and shop searches to the clipboard.
- The key hook (`core/src/keys.rs`) only listens. The one thing the app takes from the game is its own key binds ([0007](0007-panels-never-get-in-the-way.md)).
