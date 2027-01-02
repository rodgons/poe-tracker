# In-game panels take the mouse, never the keyboard, and only over the game

The Corner, Gem and Guide panels sit over a game where a lost key press can kill the Character. So a panel never takes keyboard focus, shows only while Path of Exile is the frontmost app, and stays inside its window. Each is toggled by its own hotkey; leaving the game hides them all, and coming back doesn't reopen them. Click-through panels were considered (docs/research/partial-click-through.md), but zooming, dragging and copying need the mouse.

The game ignores modifiers and would read ⌥/Alt+P as P, so while it's in front the app registers its binds as OS hot keys and the game never sees them: the three panel toggles always, zoom and pan only while the Corner panel shows. Every other key, Esc included, reaches the game.

## Consequences

- Every bind needs Alt, Ctrl or Cmd (`Binds::check`). A bare key would vanish from the game, chat included; older saves with one are repaired at launch.
- When the OS refuses a hot key (another app has it), the listen-only hook still hears it, but the game sees it too.
- Showing a window without focus is our own code for each OS (`app/src/native.rs`), and on Linux the app runs under XWayland, where panels can float and the hook can hear keys.
- The Main window is an ordinary window and may take focus, so it never opens by itself over the game, except when there's something the player must see (first run, What's new, a missing permission) or a Re-sync needs them.
