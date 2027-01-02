# The Client log drives progress; the profile only corrects it

Progress could come from polling the player's pathofexile.com profile, which is complete but rate-limited, often private and only as fresh as the last request. Instead `Client.txt` is the live source: points, levels, areas, deaths and time all come from its lines, so the app keeps up with no input and no account. The profile import sets the starting point (the Seed) and settles what the log leaves open.

The rules that follow from the log's gaps:

- **Who is playing.** Only a level-up line names the Character. Lines count for the followed Character until one names another; then the app follows that Character's latest Loadout, or pauses if it has none.
- **Before anyone is named** (the game or the app just started), lines count straight away but can be undone. If another Character turns out to be playing, the followed one goes back to how it was, and the lines are played again on the other's Loadout if it has one. Only the log's doing is undone: what the player chose by hand in the meantime stays.
- **Refunds** stay Allocated as Pending refunds until an import on the next area change, or a Re-sync, says what happened.
- **The Leveling guide moves forward by itself and never back.** Entering the current step's area, or a later step's, moves it on. Towns, hideouts and zones already passed leave it. Only the player moves it back.
- **The Run timer** counts the time between area changes; over 15 minutes, or across a game start, is a break.
- **Other players write in the log too.** Chat never counts, and only the followed Character's own deaths do.

## Consequences

- The level-up and death lines are in the game client's language, whatever the app's: `core/data/log-phrases.json` has one of each per client language. Area changes are logged in English on every client. We assume the passive point lines are too, but have no sample from another language to prove it (docs/research/client-log-languages.md).
- What there is to undo is kept in memory (up to 5000 lines). If the app itself restarts between a game start and the first level-up, the lines before that stay with the followed Character until a Re-sync.
