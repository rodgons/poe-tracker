# One JSON file, saved as things happen

Everything the app remembers is one file, `settings.json` in the OS config folder: no database, no Save button outside the Build editor, nothing in the cloud. It's small enough to rewrite whole and simple enough to read, mend or copy by hand. (Where the windows are and how they're zoomed is apart, in `main-window.json` and `ui.json`, and may be lost without harm.)

- **A Loadout belongs to a Build, progress to a Character.** Points and league are kept by Character name (any letter case), as is Leveling guide progress, and shared by all of its Loadouts. A Loadout linked to no Character keeps its own points. The active Loadout's fields sit at the top of the file and its entry in the list is a snapshot, so **anything that changes which Loadout or Character is active calls `Saved::stash` first**, or the old one loses what it did since.
- **Writes are whole or not at all** (`store::write_atomic`). What the player does is saved before the window says it's done, and shows any error; what the log and imports do goes through one writer thread, so the disk never holds up the log. States are numbered, so an older one never lands over a newer one, and quitting flushes.
- **A file that can't be read is set aside** as `settings.json.bad`, never overwritten.
- **Old files always load.** A new field has a default, and a missing one means how the app behaved before it. There's no version number and no migration step.
- **A Loadout code never overwrites.** Importing one adds a Loadout; a Character already here keeps its points and progress.
